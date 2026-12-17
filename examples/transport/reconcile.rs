//! Existing Negentropy V1 implementation; no reconciliation algorithm here.
use super::socket::Result;
use binostr::{protocol::NEG_FRAME_BYTES, NostrEvent};
use negentropy::{Id, Negentropy, NegentropyStorageVector};

pub type Engine = Negentropy<'static, NegentropyStorageVector>;
pub fn engine(events: &[NostrEvent]) -> Result<Engine> {
    let mut storage = NegentropyStorageVector::new();
    for event in events {
        storage.insert(event.created_at.try_into()?, Id::from_byte_array(event.id))?;
    }
    storage.seal()?;
    Ok(Negentropy::owned(storage, NEG_FRAME_BYTES as u64)?)
}

pub struct Session {
    pub engine: Engine,
    pub created: std::time::Instant,
}

pub async fn client<S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static>(
    ws: &mut yawc::WebSocket<S>,
    format: binostr::stats::Format,
    mut local: super::session::Store,
    expected: &[NostrEvent],
    raw: bool,
) -> Result<serde_json::Value> {
    use super::session::{receive, send};
    use binostr::protocol::{Filter, Message, NegPayload};
    use std::{
        collections::{BTreeMap, BTreeSet},
        time::Instant,
    };
    let oracle: BTreeMap<_, _> = expected.iter().map(|e| (e.id, e)).collect();
    let start = Instant::now();
    let mut engine = engine(&local.select(&[Filter::default()]))?;
    let index_ns = start.elapsed().as_nanos();
    let mut query = engine.initiate()?;
    let (mut neg_tx, mut neg_rx, mut transfer_tx, mut transfer_rx) = (0, 0, 0, 0);
    let (mut have_all, mut need_all) = (BTreeSet::new(), BTreeSet::new());
    let mut transcript = Vec::new();
    let mut transfer_ns = 0;
    for round in 0..1024 {
        transcript.push(hex::encode(&query));
        let payload = NegPayload::new(query, raw);
        let message = if round == 0 {
            Message::NegOpen("sync".into(), Filter::default(), payload)
        } else {
            Message::NegMsg("sync".into(), payload)
        };
        neg_tx += send(ws, format, &message).await?;
        let (message, bytes) = receive(ws, format).await?;
        neg_rx += bytes;
        let Message::NegMsg(id, payload) = message else {
            return Err(format!("NEG refused: {message:?}").into());
        };
        if id != "sync" || matches!(payload, NegPayload::Raw(_)) != raw {
            return Err("NEG profile/id mismatch".into());
        }
        let response = payload.bytes()?;
        transcript.push(hex::encode(&response));
        let (mut have, mut need) = (Vec::new(), Vec::new());
        let next = engine.reconcile_with_ids(&response, &mut have, &mut need)?;
        let have: BTreeSet<_> = have.into_iter().map(|id| id.to_bytes()).collect();
        let need: BTreeSet<_> = need.into_iter().map(|id| id.to_bytes()).collect();
        if have.iter().any(|id| !have_all.insert(*id))
            || need.iter().any(|id| !need_all.insert(*id))
        {
            return Err("duplicate reconciliation difference".into());
        }
        let transfer = Instant::now();
        for id in &have {
            let event = local
                .select(&[Filter {
                    ids: Some(vec![hex::encode(id)]),
                    ..Default::default()
                }])
                .pop()
                .ok_or("NEG offered unknown local event")?;
            transfer_tx += send(ws, format, &Message::Publish(event)).await?;
            let (reply, bytes) = receive(ws, format).await?;
            transfer_rx += bytes;
            if !matches!(reply, Message::Ok(ref key, true, _) if key == &hex::encode(id)) {
                return Err("sync upload rejected".into());
            }
        }
        let need: Vec<_> = need.into_iter().collect();
        for chunk in need.chunks(64) {
            transfer_tx += send(
                ws,
                format,
                &Message::Req(
                    "missing".into(),
                    vec![Filter {
                        ids: Some(chunk.iter().map(hex::encode).collect()),
                        ..Default::default()
                    }],
                ),
            )
            .await?;
            let mut seen = BTreeSet::new();
            loop {
                let (reply, bytes) = receive(ws, format).await?;
                transfer_rx += bytes;
                match reply {
                    Message::Event(sub, event) if sub == "missing" => {
                        if !chunk.contains(&event.id)
                            || !seen.insert(event.id)
                            || oracle
                                .get(&event.id)
                                .is_none_or(|original| **original != event)
                        {
                            return Err("misrouted, duplicate or changed missing event".into());
                        }
                        local.insert(event)?;
                    }
                    Message::Eose(sub) if sub == "missing" => break,
                    _ => return Err("unexpected missing transfer reply".into()),
                }
            }
            if seen.len() != chunk.len() {
                return Err("incomplete missing-event transfer".into());
            }
            transfer_tx += send(ws, format, &Message::Close("missing".into())).await?;
        }
        transfer_ns += transfer.elapsed().as_nanos();
        match next {
            Some(bytes) => query = bytes,
            None => break,
        }
        if round == 1023 {
            return Err("reconciliation round limit".into());
        }
    }
    let exchange_ns = start.elapsed().as_nanos() - index_ns;
    neg_tx += send(ws, format, &Message::NegClose("sync".into())).await?;
    let local_ids: BTreeSet<_> = local
        .select(&[Filter::default()])
        .iter()
        .map(|e| e.id)
        .collect();
    if local_ids != oracle.keys().copied().collect() {
        return Err("client did not converge".into());
    }
    transfer_tx += send(
        ws,
        format,
        &Message::Req("verify".into(), vec![Filter::default()]),
    )
    .await?;
    let mut seen = BTreeSet::new();
    loop {
        let (reply, bytes) = receive(ws, format).await?;
        transfer_rx += bytes;
        match reply {
            Message::Event(sub, event) if sub == "verify" => {
                binostr::validation::validate(&event, &Default::default())?;
                if !seen.insert(event.id)
                    || oracle
                        .get(&event.id)
                        .is_none_or(|original| **original != event)
                {
                    return Err("relay convergence mismatch".into());
                }
            }
            Message::Eose(sub) if sub == "verify" => break,
            _ => return Err("unexpected convergence reply".into()),
        }
    }
    if seen != local_ids {
        return Err("relay did not converge".into());
    }
    transfer_tx += send(ws, format, &Message::Close("verify".into())).await?;
    Ok(
        serde_json::json!({"sync_duration_ns": start.elapsed().as_nanos(), "index_duration_ns": index_ns,
        "neg_exchange_wall_ns": exchange_ns, "transfer_duration_ns": transfer_ns,
        "stage_note": "NEG exchange includes interleaved transfers; convergence fetch included in total",
        "upload_events": have_all.len(), "download_events": need_all.len(), "validated_union_events": seen.len(),
        "neg_application_tx_bytes": neg_tx, "neg_application_rx_bytes": neg_rx,
        "transfer_application_tx_bytes": transfer_tx, "transfer_application_rx_bytes": transfer_rx,
        "library_messages_hex": transcript, "payload_profile": if raw { "experimental_raw" } else { "nip77_hex" }}),
    )
}
