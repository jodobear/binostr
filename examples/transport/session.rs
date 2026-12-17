//! One shared in-memory relay policy and validated client path for all codecs.

use super::{
    dataset,
    socket::{self, Compression, Result},
    traffic::Observations,
};
use binostr::{
    protocol::{self, CountResponse, Filter, Message, NegPayload},
    stats::Format,
    validation, NostrEvent,
};
use futures_util::SinkExt;
use std::{
    collections::{BTreeMap, BTreeSet},
    time::Instant,
};
use tokio::io::{AsyncRead, AsyncWrite};
use yawc::{Frame, OpCode, WebSocket};

pub const FORMATS: [Format; 3] = [Format::Json, Format::CborPacked, Format::MessagePack];
pub fn profile(format: Format) -> Option<&'static str> {
    match format {
        Format::CborPacked => Some("binostr.cbor.v1"),
        Format::MessagePack => Some("binostr.msgpack.v1"),
        _ => None,
    }
}
pub fn raw_profile(format: Format, raw: bool) -> Option<&'static str> {
    if !raw {
        return profile(format);
    }
    match format {
        Format::CborPacked => Some("binostr.cbor.raw.v1"),
        Format::MessagePack => Some("binostr.msgpack.raw.v1"),
        _ => None,
    }
}
pub async fn send<S: AsyncRead + AsyncWrite + Unpin + Send + 'static>(
    ws: &mut WebSocket<S>,
    format: Format,
    message: &Message,
) -> Result<usize> {
    let bytes = protocol::encode(message, format)?;
    let len = bytes.len();
    let frame = if format == Format::Json {
        Frame::text(bytes)
    } else {
        Frame::binary(bytes)
    };
    ws.send(frame).await?;
    Ok(len)
}
pub async fn receive<S: AsyncRead + AsyncWrite + Unpin + Send + 'static>(
    ws: &mut WebSocket<S>,
    format: Format,
) -> Result<(Message, usize)> {
    loop {
        let frame = ws.next_frame().await?;
        if frame.opcode() == OpCode::Ping || frame.opcode() == OpCode::Pong {
            continue;
        }
        let expected = if format == Format::Json {
            OpCode::Text
        } else {
            OpCode::Binary
        };
        if frame.opcode() != expected {
            return Err("unexpected WebSocket opcode".into());
        }
        return Ok((
            protocol::decode(frame.payload(), format)?,
            frame.payload().len(),
        ));
    }
}

#[derive(Default)]
pub struct Store {
    events: BTreeMap<[u8; 32], NostrEvent>,
    bytes: usize,
}
impl Store {
    fn charge(event: &NostrEvent) -> usize {
        std::mem::size_of::<NostrEvent>()
            + event.content.len()
            + event
                .tags
                .iter()
                .map(|tag| {
                    std::mem::size_of::<Vec<String>>()
                        + tag
                            .iter()
                            .map(|v| v.len() + std::mem::size_of::<String>())
                            .sum::<usize>()
                })
                .sum::<usize>()
    }
    pub fn insert(&mut self, event: NostrEvent) -> Result<bool> {
        validation::validate(&event, &Default::default())?;
        if event.kind == 22242 {
            return Err("AUTH events cannot be published".into());
        }
        if self.events.contains_key(&event.id) {
            return Ok(false);
        }
        if (20000..30000).contains(&event.kind) {
            return Ok(true);
        }
        let replaceable =
            event.kind == 0 || event.kind == 3 || (10000..20000).contains(&event.kind);
        let addressable = (30000..40000).contains(&event.kind);
        let d = |e: &NostrEvent| {
            e.tags
                .iter()
                .find(|t| t.first().is_some_and(|k| k == "d"))
                .and_then(|t| t.get(1))
                .cloned()
                .unwrap_or_default()
        };
        let old = self
            .events
            .values()
            .find(|old| {
                (replaceable || addressable)
                    && old.pubkey == event.pubkey
                    && old.kind == event.kind
                    && (!addressable || d(old) == d(&event))
            })
            .cloned();
        if let Some(old) = &old {
            if old.created_at > event.created_at
                || (old.created_at == event.created_at && old.id < event.id)
            {
                return Ok(false);
            }
        }
        let old_size = old.as_ref().map(Self::charge).unwrap_or(0);
        let next_bytes = self.bytes - old_size + Self::charge(&event);
        if next_bytes > 64 << 20 || (self.events.len() >= 50_000 && old.is_none()) {
            return Err("store capacity exceeded".into());
        }
        if let Some(old) = old {
            self.events.remove(&old.id);
        }
        self.bytes = next_bytes;
        self.events.insert(event.id, event);
        Ok(true)
    }
    pub fn select(&self, filters: &[Filter]) -> Vec<NostrEvent> {
        let mut ordered: Vec<_> = self.events.values().collect();
        ordered.sort_by(|a, b| b.created_at.cmp(&a.created_at).then(a.id.cmp(&b.id)));
        let mut ids = BTreeSet::new();
        for filter in filters {
            ids.extend(
                ordered
                    .iter()
                    .filter(|e| filter.matches(e))
                    .take(filter.limit.unwrap_or(usize::MAX))
                    .map(|e| e.id),
            );
        }
        ordered
            .into_iter()
            .filter(|e| ids.contains(&e.id))
            .cloned()
            .collect()
    }
}

pub async fn relay<S: AsyncRead + AsyncWrite + Unpin + Send + 'static>(
    ws: WebSocket<S>,
    format: Format,
) -> Result<()> {
    relay_with(ws, format, Store::default(), None, false).await
}

pub async fn relay_with<S: AsyncRead + AsyncWrite + Unpin + Send + 'static>(
    mut ws: WebSocket<S>,
    format: Format,
    mut store: Store,
    auth_url: Option<String>,
    raw: bool,
) -> Result<()> {
    let mut subscriptions = BTreeMap::<String, Vec<Filter>>::new();
    let mut neg = BTreeMap::<String, super::reconcile::Session>::new();
    let challenge = format!("{:032x}", rand::random::<u128>());
    let mut authenticated = auth_url.is_none();
    if auth_url.is_some() {
        send(&mut ws, format, &Message::AuthChallenge(challenge.clone())).await?;
    }
    loop {
        let frame =
            tokio::time::timeout(std::time::Duration::from_secs(30), ws.next_frame()).await??;
        neg.retain(|_, session| session.created.elapsed().as_secs() < 30);
        if frame.opcode() == OpCode::Close {
            // Yawc flushes its queued close reply on the next read poll.
            return match ws.next_frame().await {
                Err(yawc::WebSocketError::ConnectionClosed) => Ok(()),
                _ => Err("unexpected data after close".into()),
            };
        }
        if frame.opcode().is_control() {
            continue;
        }
        let expected = if format == Format::Json {
            OpCode::Text
        } else {
            OpCode::Binary
        };
        if frame.opcode() != expected {
            return Err("client opcode differs from negotiated codec".into());
        }
        match protocol::decode(frame.payload(), format)? {
            Message::Auth(event) => {
                let outcome = auth_url
                    .as_ref()
                    .ok_or_else(|| "AUTH not enabled".into())
                    .and_then(|url| {
                        super::auth::check(&event, url, &challenge, super::auth::now())
                    });
                let reason = outcome
                    .as_ref()
                    .err()
                    .map(|e| format!("invalid: {e}"))
                    .unwrap_or_default();
                authenticated |= outcome.is_ok();
                send(
                    &mut ws,
                    format,
                    &Message::Ok(event.id_hex(), outcome.is_ok(), reason),
                )
                .await?;
            }
            Message::Publish(event) => {
                let id = event.id_hex();
                let outcome = if authenticated {
                    store.insert(event.clone())
                } else {
                    Err("auth-required: authenticate first".into())
                };
                let (accepted, reason, live) = match outcome {
                    Ok(fresh) => (true, String::new(), fresh),
                    Err(error) => (false, format!("invalid: {error}"), false),
                };
                send(&mut ws, format, &Message::Ok(id, accepted, reason)).await?;
                if live {
                    for (sub, filters) in &subscriptions {
                        if filters.iter().any(|filter| filter.matches(&event)) {
                            send(&mut ws, format, &Message::Event(sub.clone(), event.clone()))
                                .await?;
                        }
                    }
                }
            }
            Message::Req(id, filters) => {
                if !authenticated {
                    send(
                        &mut ws,
                        format,
                        &Message::Closed(id, "auth-required: authenticate first".into()),
                    )
                    .await?;
                    continue;
                }
                if id.is_empty()
                    || id.chars().count() > 64
                    || (subscriptions.len() >= 64 && !subscriptions.contains_key(&id))
                {
                    return Err("subscription limit".into());
                }
                for event in store.select(&filters) {
                    send(&mut ws, format, &Message::Event(id.clone(), event)).await?;
                }
                send(&mut ws, format, &Message::Eose(id.clone())).await?;
                subscriptions.insert(id, filters);
            }
            Message::Close(id) => {
                subscriptions.remove(&id);
            }
            Message::Count(id, filters) => {
                let response = if authenticated {
                    Message::CountResult(
                        id,
                        CountResponse {
                            count: store.select(&filters).len() as u64,
                            approximate: None,
                        },
                    )
                } else {
                    Message::Closed(id, "auth-required: authenticate first".into())
                };
                send(&mut ws, format, &response).await?;
            }
            Message::NegOpen(id, filter, payload) => {
                neg.remove(&id);
                let outcome: Result<_> = (|| {
                    if !authenticated || id.is_empty() || id.len() > 64 || neg.len() >= 4 {
                        return Err("blocked: reconciliation limit or authentication".into());
                    }
                    if matches!(payload, NegPayload::Raw(_)) != raw {
                        return Err("blocked: payload profile mismatch".into());
                    }
                    let mut engine = super::reconcile::engine(&store.select(&[filter]))?;
                    let response = engine.reconcile(&payload.bytes()?)?;
                    Ok((engine, response))
                })();
                let response = match outcome {
                    Ok((engine, response)) => {
                        neg.insert(
                            id.clone(),
                            super::reconcile::Session {
                                engine,
                                created: Instant::now(),
                            },
                        );
                        Message::NegMsg(id, NegPayload::new(response, raw))
                    }
                    Err(error) => Message::NegErr(id, format!("closed: {error}")),
                };
                send(&mut ws, format, &response).await?;
            }
            Message::NegMsg(id, payload) => {
                let outcome: Result<_> = (|| {
                    if matches!(payload, NegPayload::Raw(_)) != raw {
                        return Err("blocked: payload profile mismatch".into());
                    }
                    let session = neg.get_mut(&id).ok_or("closed: unknown reconciliation")?;
                    Ok(session.engine.reconcile(&payload.bytes()?)?)
                })();
                let response = match outcome {
                    Ok(response) => Message::NegMsg(id, NegPayload::new(response, raw)),
                    Err(error) => {
                        neg.remove(&id);
                        Message::NegErr(id, format!("closed: {error}"))
                    }
                };
                send(&mut ws, format, &response).await?;
            }
            Message::NegClose(id) => {
                neg.remove(&id);
            }
            _ => return Err("unexpected client message".into()),
        }
    }
}

pub async fn loopback(
    format: Format,
    compression: Compression,
    count: usize,
) -> Result<serde_json::Value> {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let url = format!("ws://{}/", listener.local_addr()?);
    let peer = tokio::spawn(async move {
        let (ws, _) = socket::accept_profile(&listener, compression, profile(format)).await?;
        relay(ws, format).await
    });
    let outcome = tokio::time::timeout(
        std::time::Duration::from_secs(30),
        client(&url, format, compression, count),
    )
    .await;
    match outcome {
        Ok(Ok(value)) => {
            tokio::time::timeout(std::time::Duration::from_secs(5), peer).await???;
            Ok(value)
        }
        failed => {
            peer.abort();
            match failed {
                Ok(Err(error)) => Err(error),
                Err(error) => Err(error.into()),
                _ => unreachable!(),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn all_nine_real_connections_return_complete_validated_events() {
        for format in FORMATS {
            for mode in Compression::ALL {
                let result = loopback(format, mode, 3).await.unwrap();
                assert_eq!(result["validated_deliveries"], 3);
                assert_eq!(result["traffic"]["rx"]["error"], serde_json::Value::Null);
                let compressed = result["traffic"]["rx"]["compressed_frames"]
                    .as_u64()
                    .unwrap();
                assert_eq!(compressed > 0, mode != Compression::Off);
            }
        }
    }
    #[tokio::test]
    async fn zero_history_stays_live_and_duplicate_id_does_not_bypass_signature_check() {
        let format = Format::Json;
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("ws://{}/", listener.local_addr().unwrap());
        let peer = tokio::spawn(async move {
            let (ws, _) = socket::accept_profile(&listener, Compression::Off, None)
                .await
                .unwrap();
            relay(ws, format).await
        });
        let (mut ws, _) = socket::connect_profile(&url, Compression::Off, None)
            .await
            .unwrap();
        send(
            &mut ws,
            format,
            &Message::Req(
                "live".into(),
                vec![Filter {
                    limit: Some(0),
                    ..Default::default()
                }],
            ),
        )
        .await
        .unwrap();
        assert_eq!(
            receive(&mut ws, format).await.unwrap().0,
            Message::Eose("live".into())
        );
        let mut event = dataset::generate(1, dataset::SEED).remove(0);
        send(&mut ws, format, &Message::Publish(event.clone()))
            .await
            .unwrap();
        assert_eq!(
            receive(&mut ws, format).await.unwrap().0,
            Message::Ok(event.id_hex(), true, String::new())
        );
        assert_eq!(
            receive(&mut ws, format).await.unwrap().0,
            Message::Event("live".into(), event.clone())
        );
        event.sig[0] ^= 1;
        send(&mut ws, format, &Message::Publish(event))
            .await
            .unwrap();
        assert!(matches!(
            receive(&mut ws, format).await.unwrap().0,
            Message::Ok(_, false, _)
        ));
        ws.send(Frame::close(yawc::close::CloseCode::Normal, b""))
            .await
            .unwrap();
        peer.await.unwrap().unwrap();
    }
}

pub async fn client(
    url: &str,
    format: Format,
    compression: Compression,
    count: usize,
) -> Result<serde_json::Value> {
    client_case(url, format, compression, count, "publish_fetch").await
}

pub async fn client_case(
    url: &str,
    format: Format,
    compression: Compression,
    count: usize,
    name: &str,
) -> Result<serde_json::Value> {
    let case = super::workload::Case::new(name, count)?;
    if case.raw && format == Format::Json {
        return Err("JSON raw profile unsupported".into());
    }
    if case.overlap.is_some() {
        return sync_client(url, format, compression, &case).await;
    }
    if count == 0 || count > 50_000 {
        return Err("count must be 1..=50000".into());
    }
    let events = &case.events;
    let expected: BTreeMap<_, _> = events
        .iter()
        .filter(|e| case.filters.iter().any(|filter| filter.matches(e)))
        .map(|e| (e.id, e))
        .collect();
    let mut latencies = Vec::with_capacity(count);
    let measured = super::resources::Measurement::start();
    let measurement_start = Instant::now();
    let (mut ws, stats): (_, Observations) =
        socket::connect_profile(url, compression, profile(format)).await?;
    let (mut app_tx, mut app_rx) = (0, 0);
    let auth_transcript = if case.auth {
        Some(authenticate(&mut ws, format, url).await?)
    } else {
        None
    };
    let start = Instant::now();
    for event in events {
        let sent = Instant::now();
        app_tx += send(&mut ws, format, &Message::Publish(event.clone())).await?;
        let (reply, len) = receive(&mut ws, format).await?;
        app_rx += len;
        if reply != Message::Ok(event.id_hex(), true, String::new()) {
            return Err(format!("publish not accepted: {reply:?}").into());
        }
        latencies.push(sent.elapsed().as_nanos() as u64);
    }
    let publish_ns = start.elapsed().as_nanos();
    if case.auth {
        app_tx += send(
            &mut ws,
            format,
            &Message::Count("count".into(), vec![Filter::default(), Filter::default()]),
        )
        .await?;
        let (reply, len) = receive(&mut ws, format).await?;
        app_rx += len;
        if reply
            != Message::CountResult(
                "count".into(),
                CountResponse {
                    count: count as u64,
                    approximate: None,
                },
            )
        {
            return Err("COUNT oracle mismatch".into());
        }
    }
    let requested = Instant::now();
    app_tx += send(&mut ws, format, &Message::Req("bulk".into(), case.filters)).await?;
    let mut seen = BTreeSet::new();
    loop {
        let (reply, len) = receive(&mut ws, format).await?;
        app_rx += len;
        match reply {
            Message::Event(sub, event) if sub == "bulk" => {
                validation::validate(&event, &Default::default())?;
                if expected
                    .get(&event.id)
                    .is_none_or(|original| **original != event)
                    || !seen.insert(event.id)
                {
                    return Err("unexpected/duplicate event".into());
                }
            }
            Message::Eose(sub) if sub == "bulk" => break,
            _ => return Err("unexpected fetch reply".into()),
        }
    }
    if seen != expected.keys().copied().collect() {
        return Err("EOSE before complete validated result".into());
    }
    let request_ns = requested.elapsed().as_nanos();
    app_tx += send(&mut ws, format, &Message::Close("bulk".into())).await?;
    ws.send(Frame::close(yawc::close::CloseCode::Normal, b""))
        .await?;
    if ws.next_frame().await?.opcode() != OpCode::Close {
        return Err("missing WebSocket close acknowledgement".into());
    }
    let measurement_ns = measurement_start.elapsed().as_nanos();
    let resources = measured.finish();
    Ok(serde_json::json!({
        "schema_version": 1, "scenario": case.name, "evidence": "measured", "outcome": "success", "auth_transcript": auth_transcript,
        "codec": format.short_name(), "compression": compression.name(), "seed": dataset::SEED,
        "event_count": count, "corpus_id_sha256": dataset::fingerprint(events), "validated_deliveries": seen.len(),
        "publish_duration_ns": publish_ns, "fetch_duration_ns": request_ns, "publish_latency_ns": latencies,
        "application_tx_bytes": app_tx, "application_rx_bytes": app_rx, "traffic": *stats.lock().unwrap(),
        "network_bytes": null, "packets": null, "unavailable_reason": "packet capture not attached", "resources": resources,
        "measurement_duration_ns": measurement_ns, "resource_window": "connect through validated fetch and close handshake; report construction excluded",
    }))
}

async fn authenticate<S: AsyncRead + AsyncWrite + Unpin + Send + 'static>(
    ws: &mut WebSocket<S>,
    format: Format,
    url: &str,
) -> Result<serde_json::Value> {
    let (message, _) = receive(ws, format).await?;
    let Message::AuthChallenge(challenge) = message else {
        return Err("AUTH challenge missing".into());
    };
    let event = super::auth::event(url, &challenge);
    send(ws, format, &Message::Auth(event.clone())).await?;
    if !matches!(receive(ws, format).await?.0, Message::Ok(id, true, _) if id == event.id_hex()) {
        return Err("AUTH refused".into());
    }
    Ok(
        serde_json::json!({"challenge": challenge, "url": url, "event": binostr::event::NostrEventJson::from(&event)}),
    )
}

async fn sync_client(
    url: &str,
    format: Format,
    compression: Compression,
    case: &super::workload::Case,
) -> Result<serde_json::Value> {
    let local = case.initial(false)?;
    let measured = super::resources::Measurement::start();
    let start = Instant::now();
    let (mut ws, traffic) =
        socket::connect_profile(url, compression, raw_profile(format, case.raw)).await?;
    let sync = super::reconcile::client(&mut ws, format, local, &case.events, case.raw).await?;
    ws.send(Frame::close(yawc::close::CloseCode::Normal, b""))
        .await?;
    if ws.next_frame().await?.opcode() != OpCode::Close {
        return Err("missing close reply".into());
    }
    let duration = start.elapsed().as_nanos();
    let resources = measured.finish();
    Ok(
        serde_json::json!({"schema_version": 1, "scenario": case.name, "codec": format.short_name(),
        "compression": compression.name(), "seed": dataset::SEED, "event_count": case.events.len(),
        "corpus_id_sha256": dataset::fingerprint(&case.events), "evidence": "measured", "outcome": "success",
        "validated_deliveries": sync["validated_union_events"], "sync": sync, "traffic": *traffic.lock().unwrap(),
        "resources": resources, "measurement_duration_ns": duration}),
    )
}
