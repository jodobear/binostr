//! Signed deterministic benchmark events. These keys are public test inputs.

use binostr::{validation, NostrEvent};
use rand::{RngCore, SeedableRng};
use secp256k1::{Keypair, Secp256k1, SecretKey};
use sha2::{Digest, Sha256};

pub const SEED: u64 = 0x4249_4e4f_5354_5201;
pub const EPOCH: i64 = 1_700_000_000;

pub fn secret_bytes(seed: u64, index: u64) -> [u8; 32] {
    Sha256::digest([seed.to_be_bytes(), index.to_be_bytes()].concat()).into()
}

pub fn signed(
    seed: u64,
    index: u64,
    kind: u16,
    content: String,
    tags: Vec<Vec<String>>,
    epoch: i64,
) -> NostrEvent {
    let key_bytes = secret_bytes(seed, index);
    let key = SecretKey::from_byte_array(key_bytes).expect("deterministic fixture secret is valid");
    let secp = Secp256k1::new();
    let pair = Keypair::from_secret_key(&secp, &key);
    let mut event = NostrEvent {
        id: [0; 32],
        pubkey: pair.x_only_public_key().0.serialize(),
        created_at: epoch,
        kind,
        tags,
        content,
        sig: [0; 64],
    };
    event.id = validation::compute_id(&event);
    event.sig = *secp.sign_schnorr_no_aux_rand(&event.id, &pair).as_ref();
    event
}

pub fn generate(count: usize, seed: u64) -> Vec<NostrEvent> {
    let mut rng = rand::rngs::StdRng::seed_from_u64(seed);
    (0..count)
        .map(|index| {
            let mut data = [0; 32];
            rng.fill_bytes(&mut data);
            signed(
                seed,
                index as u64,
                1,
                format!("Seeded benchmark note {index}. {}", hex::encode(data)),
                vec![
                    vec!["t".into(), "benchmark".into()],
                    vec!["custom".into(), "DEADBEEF".into(), "deadbeef".into()],
                ],
                EPOCH + index as i64,
            )
        })
        .collect()
}

pub fn fingerprint(events: &[NostrEvent]) -> String {
    let mut hash = Sha256::new();
    for event in events {
        hash.update(event.id);
    }
    hex::encode(hash.finalize())
}

#[derive(serde::Serialize)]
pub struct SetSummary {
    pub events: usize,
    pub id_set_sha256: String,
}
pub fn set_summary(mut ids: Vec<[u8; 32]>) -> SetSummary {
    ids.sort_unstable();
    ids.dedup();
    let mut hash = Sha256::new();
    for id in &ids {
        hash.update(id);
    }
    SetSummary {
        events: ids.len(),
        id_set_sha256: hex::encode(hash.finalize()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn deterministic_fixtures_survive_all_three_codecs_and_validation() {
        use binostr::stats::{self, Format};
        let events = generate(8, SEED);
        assert_eq!(events, generate(8, SEED));
        assert_ne!(events, generate(8, SEED + 1));
        for event in events {
            for format in [Format::Json, Format::CborPacked, Format::MessagePack] {
                let decoded =
                    stats::deserialize(&stats::serialize(&event, format), format).unwrap();
                assert_eq!(event, decoded);
                validation::validate(&decoded, &validation::EventLimits::default()).unwrap();
            }
        }
    }
}
