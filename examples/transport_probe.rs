//! Dependency proof through real TCP, captured frames and independent inflation.

#[path = "transport/dataset.rs"]
mod dataset;
#[path = "transport/socket.rs"]
mod socket;
#[path = "transport/traffic.rs"]
mod traffic;

use flate2::{Decompress, FlushDecompress};
use futures_util::SinkExt;
use rand::{RngCore, SeedableRng};
use socket::{Compression, Result};
use tokio::net::TcpListener;
use yawc::Frame;

fn inflates(decoder: &mut Decompress, bytes: &[u8], expected: &[u8]) -> bool {
    let mut input = bytes.to_vec();
    input.extend_from_slice(&[0, 0, 255, 255]);
    let mut output = Vec::with_capacity(expected.len() + 1024);
    decoder
        .decompress_vec(&input, &mut output, FlushDecompress::Sync)
        .is_ok()
        && output == expected
}

async fn probe(mode: Compression) -> Result<serde_json::Value> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let url = format!("ws://{}/", listener.local_addr()?);
    let peer = tokio::spawn(async move {
        let (mut ws, _) = socket::accept(&listener, mode).await?;
        for _ in 0..2 {
            let frame = ws.next_frame().await?;
            ws.send(Frame::binary(frame.payload().clone())).await?;
        }
        Ok::<_, socket::Error>(())
    });
    let (mut ws, stats) = socket::connect(&url, mode).await?;
    let mut payload = vec![0; 8192];
    rand::rngs::StdRng::seed_from_u64(42).fill_bytes(&mut payload);
    for _ in 0..2 {
        ws.send(Frame::binary(payload.clone())).await?;
        let frame = ws.next_frame().await?;
        assert_eq!(frame.payload().as_ref(), payload);
    }
    peer.await??;
    let guard = stats.lock().unwrap();
    for direction in [&guard.tx, &guard.rx] {
        assert!(direction.error.is_none());
        assert_eq!(direction.samples.len(), 2);
        if mode == Compression::Off {
            assert_eq!(direction.compressed_frames, 0);
        } else {
            assert_eq!(direction.compressed_frames, 2);
            let mut persistent = Decompress::new(false);
            for (_, sample) in &direction.samples {
                if mode == Compression::Reset {
                    persistent.reset(false);
                }
                assert!(inflates(&mut persistent, sample, &payload));
            }
            let independent = inflates(
                &mut Decompress::new(false),
                &direction.samples[1].1,
                &payload,
            );
            assert_eq!(independent, mode == Compression::Reset);
        }
    }
    Ok(
        serde_json::json!({"mode": mode.name(), "traffic": *guard, "dictionary_verified_both_directions": true}),
    )
}

#[tokio::main]
async fn main() -> Result<()> {
    let events = dataset::generate(8, dataset::SEED);
    for event in &events {
        binostr::validation::validate(event, &Default::default())?;
    }
    let mut left = negentropy::NegentropyStorageVector::new();
    let mut right = negentropy::NegentropyStorageVector::new();
    for (i, event) in events.iter().enumerate() {
        if i < 6 {
            left.insert(
                event.created_at as u64,
                negentropy::Id::from_slice(&event.id)?,
            )?;
        }
        if i >= 2 {
            right.insert(
                event.created_at as u64,
                negentropy::Id::from_slice(&event.id)?,
            )?;
        }
    }
    left.seal()?;
    right.seal()?;
    let mut client = negentropy::Negentropy::owned(left, 4096)?;
    let mut relay = negentropy::Negentropy::owned(right, 4096)?;
    let mut query = client.initiate()?;
    let (mut have, mut need) = (Vec::new(), Vec::new());
    loop {
        let response = relay.reconcile(&query)?;
        match client.reconcile_with_ids(&response, &mut have, &mut need)? {
            Some(next) => query = next,
            None => break,
        }
    }
    assert_eq!(have.len(), 2);
    assert_eq!(need.len(), 2);
    for (ids, expected) in [(&have, &events[..2]), (&need, &events[6..])] {
        for event in expected {
            assert!(ids.contains(&negentropy::Id::from_slice(&event.id)?));
        }
    }
    println!(
        "{}",
        serde_json::json!({"fixture_id_sha256": dataset::fingerprint(&events), "negentropy_missing_ids_verified": true})
    );
    for mode in Compression::ALL {
        let report =
            tokio::time::timeout(std::time::Duration::from_secs(10), probe(mode)).await??;
        println!("{}", serde_json::to_string(&report)?);
    }
    Ok(())
}
