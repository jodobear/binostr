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
        let (mut ws, _) = socket::accept_profile(&listener, mode, None).await?;
        for _ in 0..2 {
            let frame = ws.next_frame().await?;
            ws.send(Frame::binary(frame.payload().clone())).await?;
        }
        Ok::<_, socket::Error>(())
    });
    let (mut ws, stats) = socket::connect_profile(&url, mode, None).await?;
    {
        let mut stats = stats.lock().unwrap();
        stats.tx.capture_samples = true;
        stats.rx.capture_samples = true;
    }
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
        serde_json::json!({"fixture_id_sha256": dataset::fingerprint(&events), "negentropy_missing_ids_verified": true,
            "union": dataset::set_summary(events.iter().map(|event| event.id).collect())})
    );
    for mode in Compression::ALL {
        let report =
            tokio::time::timeout(std::time::Duration::from_secs(10), probe(mode)).await??;
        println!("{}", serde_json::to_string(&report)?);
    }
    Ok(())
}

#[cfg(test)]
mod wire_tests {
    use super::*;
    #[tokio::test]
    async fn unnegotiated_or_illegal_compression_bits_are_rejected() {
        use tokio::io::AsyncWriteExt;
        for first in [0xc9, 0xc0, 0xc1] {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let url = format!("ws://{}/", listener.local_addr().unwrap());
            let peer = tokio::spawn(async move {
                let (mut ws, _) = socket::accept_profile(&listener, Compression::Off, None)
                    .await
                    .unwrap();
                assert!(ws.next_frame().await.is_err());
            });
            let stream = tokio::net::TcpStream::connect(listener_address(&url))
                .await
                .unwrap()
                .into_std()
                .unwrap();
            let mut injector =
                tokio::net::TcpStream::from_std(stream.try_clone().unwrap()).unwrap();
            let (tap, _) =
                traffic::Tap::new(tokio::net::TcpStream::from_std(stream).unwrap()).unwrap();
            let _ws = yawc::WebSocket::handshake(
                url.parse().unwrap(),
                tap,
                yawc::Options::default().without_compression(),
            )
            .await
            .unwrap();
            // Masked empty PING, continuation, or TEXT with forbidden RSV1.
            injector
                .write_all(&[first, 0x80, 1, 2, 3, 4])
                .await
                .unwrap();
            tokio::time::timeout(std::time::Duration::from_secs(5), peer)
                .await
                .unwrap()
                .unwrap();
        }
    }
    #[tokio::test]
    async fn inflated_message_limit_rejects_small_compressed_bomb() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("ws://{}/", listener.local_addr().unwrap());
        let peer = tokio::spawn(async move {
            let (mut ws, _) = socket::accept_profile(&listener, Compression::Takeover, None)
                .await
                .unwrap();
            assert!(ws.next_frame().await.is_err());
        });
        let (mut ws, _) = socket::connect_profile(&url, Compression::Takeover, None)
            .await
            .unwrap();
        ws.send(Frame::binary(vec![0; 3 << 20])).await.unwrap();
        tokio::time::timeout(std::time::Duration::from_secs(5), peer)
            .await
            .unwrap()
            .unwrap();
    }
    #[tokio::test]
    async fn valid_fragmentation_returns_original_complete_message() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("ws://{}/", listener.local_addr().unwrap());
        let peer = tokio::spawn(async move {
            let (mut ws, _) = socket::accept_profile(&listener, Compression::Off, None)
                .await
                .unwrap();
            assert_eq!(
                ws.next_frame().await.unwrap().payload().as_ref(),
                vec![42; 16384]
            );
        });
        let stream = tokio::net::TcpStream::connect(listener_address(&url))
            .await
            .unwrap();
        let (tap, observations) = traffic::Tap::new(stream).unwrap();
        let mut ws = yawc::WebSocket::handshake(
            url.parse().unwrap(),
            tap,
            yawc::Options::default()
                .without_compression()
                .with_max_fragment_size(4096),
        )
        .await
        .unwrap();
        ws.send(Frame::binary(vec![42; 16384])).await.unwrap();
        tokio::time::timeout(std::time::Duration::from_secs(5), peer)
            .await
            .unwrap()
            .unwrap();
        assert!(observations.lock().unwrap().tx.frames > 1);
    }
    fn listener_address(url: &str) -> &str {
        url.strip_prefix("ws://").unwrap().trim_end_matches('/')
    }
}
