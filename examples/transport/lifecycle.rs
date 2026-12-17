//! Real subscriptions and reconnects share relay/store/validation with finite fetch.
use super::{
    dataset, resources,
    session::{self, receive, send},
    socket::{self, Compression, Result},
    workload::Case,
};
use binostr::{
    protocol::{Filter, Message},
    stats::Format,
    validation,
};
use futures_util::SinkExt;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::io::{AsyncRead, AsyncWrite};
use yawc::{Frame, OpCode, WebSocket};

pub async fn close<S: AsyncRead + AsyncWrite + Unpin + Send + 'static>(
    ws: &mut WebSocket<S>,
) -> Result<()> {
    ws.send(Frame::close(yawc::close::CloseCode::Normal, b""))
        .await?;
    if ws.next_frame().await?.opcode() != OpCode::Close {
        return Err("missing close reply".into());
    }
    Ok(())
}

#[derive(serde::Serialize)]
struct Operation {
    id: String,
    scheduled_ns: u64,
    actual_start_ns: Option<u64>,
    completion_ns: Option<u64>,
}

pub async fn live(
    url: &str,
    format: Format,
    mode: Compression,
    case: &Case,
) -> Result<serde_json::Value> {
    let expected = Arc::new(
        case.events
            .iter()
            .map(|event| (event.id, event.clone()))
            .collect::<BTreeMap<_, _>>(),
    );
    let groups: Vec<Arc<BTreeSet<_>>> = (0..3)
        .map(|group| {
            Arc::new(
                case.events
                    .iter()
                    .enumerate()
                    .filter(|(index, _)| group == 0 || index % 2 == group - 1)
                    .map(|(_, event)| event.id)
                    .collect(),
            )
        })
        .collect();
    let mut samples: Vec<_> = case
        .events
        .iter()
        .map(|event| Operation {
            id: event.id_hex(),
            scheduled_ns: 0,
            actual_start_ns: None,
            completion_ns: None,
        })
        .collect();
    let (final_set, final_ids) =
        tokio::sync::watch::channel::<Option<Arc<BTreeSet<[u8; 32]>>>>(None);
    resources::start_barrier()?;
    let measured = resources::Measurement::start();
    let start = Instant::now();
    let mut readers = tokio::task::JoinSet::new();
    let mut traffic = Vec::with_capacity(case.clients + 1);
    for index in 0..case.clients {
        let (mut ws, stats) = socket::connect_profile(url, mode, session::profile(format)).await?;
        traffic.push(stats);
        let id = format!("live-{index}");
        let group = index % 3;
        let tags = if group == 0 {
            BTreeMap::new()
        } else {
            [(
                "#t".into(),
                vec![if group == 1 {
                    "benchmark-even".into()
                } else {
                    "benchmark-odd".into()
                }],
            )]
            .into()
        };
        let mut tx = send(
            &mut ws,
            format,
            &Message::Req(
                id.clone(),
                vec![Filter {
                    limit: Some(0),
                    tags,
                    ..Default::default()
                }],
            ),
        )
        .await?;
        let (reply, mut rx) = receive(&mut ws, format).await?;
        if reply != Message::Eose(id.clone()) {
            return Err("subscription barrier failed".into());
        }
        let expected = expected.clone();
        let group_ids = groups[group].clone();
        let mut final_ids = final_ids.clone();
        readers.spawn(async move {
            let mut seen = BTreeSet::new();
            let mut completions = Vec::with_capacity(expected.len());
            let mut target = None;
            let mut target_count = 0;
            loop {
                if target.is_some() && seen.len() == target_count { break; }
                tokio::select! {
                    update = final_ids.changed(), if target.is_none() => {
                        update?;
                        target = final_ids.borrow_and_update().clone();
                        target_count = target.as_ref().map_or(0, |ids| group_ids.intersection(ids).count());
                        if target.as_ref().is_some_and(|ids| !seen.is_subset(ids)) { return Err("unissued live event delivered".into()); }
                    }
                    reply = receive(&mut ws, format) => {
                        let (reply, bytes) = reply?;
                        rx += bytes;
                        let Message::Event(sub, event) = reply else { return Err("unexpected live reply".into()); };
                        validation::validate(&event, &Default::default())?;
                        if sub != id || !group_ids.contains(&event.id) || expected.get(&event.id) != Some(&event) || !seen.insert(event.id) { return Err("live recipient/event/duplicate mismatch".into()); }
                        completions.push((event.id, resources::monotonic_ns()?));
                    }
                }
            }
            tx += send(&mut ws, format, &Message::Close(id)).await?;
            close(&mut ws).await?;
            Ok::<_, socket::Error>((completions, tx, rx))
        });
    }
    let (mut publisher, stats) =
        socket::connect_profile(url, mode, session::profile(format)).await?;
    traffic.push(stats);
    let issue_start = tokio::time::Instant::now();
    let monotonic_start = resources::monotonic_ns()?;
    let period_ns = 1_000_000_000 / case.offered_rate;
    let issue_window = Duration::from_nanos(case.events.len() as u64 * period_ns);
    let mut ticks = tokio::time::interval_at(issue_start, Duration::from_nanos(period_ns));
    let mut issued = BTreeMap::new();
    let mut pending = BTreeMap::new();
    let mut next = 0;
    let (mut app_tx, mut app_rx) = (0, 0);
    while next < case.events.len() || !pending.is_empty() {
        tokio::select! {
            _ = ticks.tick(), if next < case.events.len() => {
                if issue_start.elapsed() >= issue_window {
                    for (index, sample) in samples.iter_mut().enumerate().skip(next) {
                        sample.scheduled_ns = monotonic_start + index as u64 * period_ns;
                    }
                    next = case.events.len();
                    continue;
                }
                let index = next;
                next += 1;
                samples[index].scheduled_ns = monotonic_start + index as u64 * period_ns;
                if pending.len() == 64 { continue; }
                let event = &case.events[index];
                let actual = resources::monotonic_ns()?;
                samples[index].actual_start_ns = Some(actual);
                issued.insert(event.id, actual);
                pending.insert(event.id_hex(), index);
                app_tx += send(&mut publisher, format, &Message::Publish(event.clone())).await?;
            }
            reply = receive(&mut publisher, format), if !pending.is_empty() => {
                let (reply, bytes) = reply?;
                app_rx += bytes;
                let Message::Ok(id, true, _) = reply else { return Err("live publish rejected".into()); };
                let index = pending.remove(&id).ok_or("unexpected publish acknowledgement")?;
                samples[index].completion_ns = Some(resources::monotonic_ns()?);
            }
        }
    }
    tokio::time::sleep_until(issue_start + issue_window).await;
    final_set.send(Some(Arc::new(issued.keys().copied().collect())))?;
    close(&mut publisher).await?;
    let mut deliveries = Vec::with_capacity(case.clients * issued.len());
    while let Some(reader) = readers.join_next().await {
        let (completed, tx, rx) = reader??;
        deliveries.extend(completed);
        app_tx += tx;
        app_rx += rx;
    }
    let drain_ns = issue_start
        .elapsed()
        .saturating_sub(issue_window)
        .as_nanos();
    let duration = start.elapsed().as_nanos();
    let counters = measured.finish();
    let expected_store = dataset::set_summary(issued.keys().copied().collect());
    let group_counts: Vec<_> = groups
        .iter()
        .map(|ids| ids.iter().filter(|id| issued.contains_key(*id)).count())
        .collect();
    let expected_deliveries: usize = (0..case.clients).map(|index| group_counts[index % 3]).sum();
    if deliveries.len() != expected_deliveries {
        return Err("live delivery count differs from recipient oracle".into());
    }
    let latency: Vec<_> = deliveries
        .iter()
        .map(|(id, completed)| completed - issued[id])
        .collect();
    let traffic: Vec<_> = traffic
        .iter()
        .map(|t| serde_json::to_value(&*t.lock().unwrap()))
        .collect::<std::result::Result<_, _>>()?;
    Ok(
        serde_json::json!({"schema_version": 1, "scenario": case.name, "codec": format.short_name(), "compression": mode.name(),
        "seed": dataset::SEED, "corpus_id_sha256": dataset::fingerprint(&case.events), "event_count": case.events.len(),
        "evidence": "measured", "outcome": if issued.len() == case.events.len() { "success" } else { "overloaded" },
        "validated_unique_events": issued.len(), "validated_deliveries": deliveries.len(), "expected_store": expected_store,
        "expected_deliveries": expected_deliveries, "recipient_groups": "all/even/odd, overlapping NIP-01 tag filters",
        "measurement_duration_ns": duration, "live_latency_ns": latency, "offered_rate_per_second": case.offered_rate,
        "issue_window_ns": issue_window.as_nanos(), "drain_ns": drain_ns, "max_outstanding": 64,
        "offered_events": case.events.len(), "issued_events": issued.len(), "offered_unissued_events": case.events.len() - issued.len(), "publish_schedule": samples,
        "application_tx_bytes": app_tx, "application_rx_bytes": app_rx,
        "process_scope": "client coordinator and all subscriber connections", "traffic": traffic, "resources": counters}),
    )
}

pub async fn reconnect(
    url: &str,
    format: Format,
    mode: Compression,
    case: &Case,
) -> Result<serde_json::Value> {
    if case.overlap.is_some() {
        return reconnect_sync(url, format, mode, case).await;
    }
    let idle = case.name.ends_with(":idle");
    if case.events.len() < 2 {
        return Err("reconnect requires at least two events".into());
    }
    let expected: BTreeMap<_, _> = case.events.iter().map(|e| (e.id, e)).collect();
    let expected_store = dataset::set_summary(case.events.iter().map(|event| event.id).collect());
    resources::start_barrier()?;
    let measured = resources::Measurement::start();
    let start = Instant::now();
    let (mut ws, first_traffic) =
        socket::connect_profile(url, mode, session::profile(format)).await?;
    let (first_auth, _, _) = session::authenticate(&mut ws, format, url).await?;
    let split = case.events.len() / 2;
    let mut previous_deliveries = BTreeSet::new();
    if !idle {
        send(
            &mut ws,
            format,
            &Message::Req(
                "catchup".into(),
                vec![Filter {
                    limit: Some(0),
                    ..Default::default()
                }],
            ),
        )
        .await?;
        if receive(&mut ws, format).await?.0 != Message::Eose("catchup".into()) {
            return Err("live reconnect barrier failed".into());
        }
    }
    for event in &case.events[..split] {
        send(&mut ws, format, &Message::Publish(event.clone())).await?;
        if !matches!(receive(&mut ws, format).await?.0, Message::Ok(id, true, _) if id == event.id_hex())
        {
            return Err("pre-disconnect publish failed".into());
        }
        if !idle {
            match receive(&mut ws, format).await?.0 {
                Message::Event(id, delivered) if id == "catchup" && &delivered == event => {
                    validation::validate(&delivered, &Default::default())?;
                    previous_deliveries.insert(delivered.id);
                }
                _ => return Err("pre-disconnect live delivery mismatch".into()),
            }
        }
    }
    let uncertain = &case.events[split];
    if !idle {
        send(&mut ws, format, &Message::Publish(uncertain.clone())).await?;
    }
    drop(ws); // No OK observed. Later query resolves this publish outcome.
    let reconnect_start = Instant::now();
    let (mut ws, second_traffic) =
        socket::connect_profile(url, mode, session::profile(format)).await?;
    let (second_auth, _, _) = session::authenticate(&mut ws, format, url).await?;
    if first_auth.challenge == second_auth.challenge {
        return Err("reconnect reused AUTH challenge".into());
    }
    let mut late_outcome = false;
    if !idle {
        send(
            &mut ws,
            format,
            &Message::Req(
                "uncertain".into(),
                vec![Filter {
                    ids: Some(vec![uncertain.id_hex()]),
                    ..Default::default()
                }],
            ),
        )
        .await?;
        loop {
            match receive(&mut ws, format).await?.0 {
                Message::Event(id, event) if id == "uncertain" && event == *uncertain => {
                    validation::validate(&event, &Default::default())?;
                    late_outcome = true;
                    previous_deliveries.insert(event.id);
                }
                Message::Eose(id) if id == "uncertain" => break,
                _ => return Err("uncertain publish lookup mismatch".into()),
            }
        }
        send(&mut ws, format, &Message::Close("uncertain".into())).await?;
    }
    for event in case.events[split..]
        .iter()
        .filter(|event| !late_outcome || event.id != uncertain.id)
    {
        send(&mut ws, format, &Message::Publish(event.clone())).await?;
        if !matches!(receive(&mut ws, format).await?.0, Message::Ok(id, true, _) if id == event.id_hex())
        {
            return Err("catch-up publish failed".into());
        }
    }
    send(
        &mut ws,
        format,
        &Message::Req("catchup".into(), vec![Filter::default()]),
    )
    .await?;
    let mut seen = BTreeSet::new();
    loop {
        match receive(&mut ws, format).await?.0 {
            Message::Event(id, event) if id == "catchup" => {
                validation::validate(&event, &Default::default())?;
                if expected.get(&event.id).is_none_or(|e| **e != event) || !seen.insert(event.id) {
                    return Err("catch-up oracle mismatch".into());
                }
            }
            Message::Eose(id) if id == "catchup" => break,
            _ => return Err("unexpected catch-up reply".into()),
        }
    }
    if seen.len() != expected.len() {
        return Err("reconnect lost events".into());
    }
    let reconnect_ns = reconnect_start.elapsed().as_nanos();
    send(&mut ws, format, &Message::Close("catchup".into())).await?;
    close(&mut ws).await?;
    let duration = start.elapsed().as_nanos();
    let counters = measured.finish();
    Ok(
        serde_json::json!({"schema_version": 1, "scenario": case.name, "codec": format.short_name(), "compression": mode.name(),
        "seed": dataset::SEED, "corpus_id_sha256": dataset::fingerprint(&case.events), "event_count": case.events.len(),
        "evidence": "measured", "outcome": "success", "validated_deliveries": seen.len() + previous_deliveries.len(),
        "validated_unique_events": seen.len(), "duplicate_deliveries": previous_deliveries.len(), "measurement_duration_ns": duration,
        "disconnect_phase": if idle { "idle" } else { "live" }, "expected_store": expected_store, "reconnect_duration_ns": reconnect_ns,
        "unknown_publish_id": if idle { None } else { Some(uncertain.id_hex()) }, "found_after_reconnect": late_outcome,
        "auth_transcripts": [first_auth.into_json(), second_auth.into_json()], "traffic": [&*first_traffic.lock().unwrap(), &*second_traffic.lock().unwrap()], "resources": counters}),
    )
}

fn requested_url(stats: &super::traffic::Observations) -> Result<String> {
    let guard = stats.lock().unwrap();
    let request = guard.rx.handshake.as_deref().ok_or("missing request")?;
    let host = request
        .lines()
        .find_map(|line| {
            line.to_lowercase()
                .starts_with("host:")
                .then(|| line[5..].trim())
        })
        .ok_or("missing host")?;
    let path = request
        .split_whitespace()
        .nth(1)
        .ok_or("missing request path")?;
    Ok(format!("ws://{host}{path}"))
}

pub async fn serve(
    listener: &tokio::net::TcpListener,
    format: Format,
    mode: Compression,
    case: &Case,
    shared: Arc<super::shared::Shared>,
) -> Result<Vec<super::traffic::Observations>> {
    let connections = if case.reconnect { 2 } else { case.clients + 1 };
    let mut peers = tokio::task::JoinSet::new();
    for index in 0..connections {
        let (ws, traffic) =
            socket::accept_profile(listener, mode, session::raw_profile(format, case.raw)).await?;
        let auth_url = if case.auth {
            Some(requested_url(&traffic)?)
        } else {
            None
        };
        let shared = shared.clone();
        let raw = case.raw;
        let allow_drop = case.reconnect && index == 0;
        peers.spawn(async move {
            let result = session::relay_shared(ws, format, shared, auth_url, raw).await;
            if let Err(error) = result {
                let closed = match error.downcast_ref::<yawc::WebSocketError>() {
                    Some(yawc::WebSocketError::ConnectionClosed) => true,
                    Some(yawc::WebSocketError::IoError(io)) => matches!(
                        io.kind(),
                        std::io::ErrorKind::BrokenPipe
                            | std::io::ErrorKind::ConnectionReset
                            | std::io::ErrorKind::ConnectionAborted
                            | std::io::ErrorKind::UnexpectedEof
                    ),
                    _ => false,
                };
                if !allow_drop || !closed {
                    return Err(error);
                }
                traffic.lock().unwrap().close_outcome =
                    Some(format!("controlled socket drop: {error}"));
            }
            Ok::<_, socket::Error>(traffic)
        });
    }
    let mut traffic = Vec::with_capacity(connections);
    while let Some(peer) = peers.join_next().await {
        traffic.push(peer??);
    }
    Ok(traffic)
}

pub async fn warmup(
    url: &str,
    format: Format,
    mode: Compression,
    seconds: u64,
    raw: bool,
) -> Result<()> {
    let event = dataset::signed(
        dataset::SEED ^ u64::MAX,
        0,
        1,
        "Warm-up fixture, disjoint identity".into(),
        Vec::new(),
        dataset::EPOCH,
    );
    let (mut ws, _) = socket::connect_profile(url, mode, session::raw_profile(format, raw)).await?;
    let start = Instant::now();
    while start.elapsed().as_secs() < seconds {
        send(&mut ws, format, &Message::Publish(event.clone())).await?;
        if !matches!(receive(&mut ws, format).await?.0, Message::Ok(id, true, _) if id == event.id_hex())
        {
            return Err("warm-up publish failed".into());
        }
        send(
            &mut ws,
            format,
            &Message::Req("warm".into(), vec![Filter::default()]),
        )
        .await?;
        match receive(&mut ws, format).await?.0 {
            Message::Event(id, received) if id == "warm" && received == event => {
                validation::validate(&received, &Default::default())?
            }
            _ => return Err("warm-up event mismatch".into()),
        }
        if receive(&mut ws, format).await?.0 != Message::Eose("warm".into()) {
            return Err("warm-up EOSE missing".into());
        }
        send(&mut ws, format, &Message::Close("warm".into())).await?;
    }
    close(&mut ws).await
}

async fn reconnect_sync(
    url: &str,
    format: Format,
    mode: Compression,
    case: &Case,
) -> Result<serde_json::Value> {
    use binostr::protocol::NegPayload;
    let local = case.initial(false)?;
    let oracle = case.events.iter().map(|event| (event.id, event)).collect();
    let expected_store = dataset::set_summary(case.events.iter().map(|event| event.id).collect());
    resources::start_barrier()?;
    let measured = resources::Measurement::start();
    let start = Instant::now();
    let (mut ws, first_traffic) =
        socket::connect_profile(url, mode, session::raw_profile(format, case.raw)).await?;
    let (first_auth, _, _) = session::authenticate(&mut ws, format, url).await?;
    let mut abandoned = super::reconcile::engine(&local.select(&[Filter::default()]))?;
    send(
        &mut ws,
        format,
        &Message::NegOpen(
            "old-sync".into(),
            Filter::default(),
            NegPayload::new(abandoned.initiate()?, case.raw),
        ),
    )
    .await?;
    if !matches!(receive(&mut ws, format).await?.0, Message::NegMsg(id, _) if id == "old-sync") {
        return Err("initial sync negotiation failed".into());
    }
    drop(ws);
    drop(abandoned);
    let resumed = Instant::now();
    let (mut ws, second_traffic) =
        socket::connect_profile(url, mode, session::raw_profile(format, case.raw)).await?;
    let (second_auth, _, _) = session::authenticate(&mut ws, format, url).await?;
    if first_auth.challenge == second_auth.challenge {
        return Err("reconnect reused challenge".into());
    }
    send(
        &mut ws,
        format,
        &Message::NegMsg("old-sync".into(), NegPayload::new(vec![0x61], case.raw)),
    )
    .await?;
    if !matches!(receive(&mut ws, format).await?.0, Message::NegErr(id, reason) if id == "old-sync" && reason.contains("unknown reconciliation"))
    {
        return Err("stale reconciliation survived disconnect".into());
    }
    let sync = super::reconcile::client(&mut ws, format, local, &oracle, case.raw).await?;
    let reconnect_ns = resumed.elapsed().as_nanos();
    close(&mut ws).await?;
    let duration = start.elapsed().as_nanos();
    let counters = measured.finish();
    Ok(
        serde_json::json!({"schema_version": 1, "scenario": case.name, "codec": format.short_name(), "compression": mode.name(),
        "seed": dataset::SEED, "corpus_id_sha256": dataset::fingerprint(&case.events), "event_count": case.events.len(),
        "evidence": "measured", "outcome": "pending_store_oracle", "expected_store": expected_store,
        "validated_deliveries": sync.download_events, "validated_unique_events": sync.download_events + sync.upload_events,
        "converged_union_events": sync.validated_union_events, "sync": sync,
        "disconnect_phase": "sync", "abandoned_state_rejected": true,
        "measurement_duration_ns": duration, "reconnect_duration_ns": reconnect_ns,
        "auth_transcripts": [first_auth.into_json(), second_auth.into_json()],
        "traffic": [&*first_traffic.lock().unwrap(), &*second_traffic.lock().unwrap()], "resources": counters}),
    )
}
