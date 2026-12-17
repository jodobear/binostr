//! Generate deterministic wire vectors for independent implementations.

use std::collections::BTreeMap;
use std::fs;

use binostr::stats::{self, Format, FormatClass};
use binostr::NostrEvent;
use serde::Serialize;
use sha2::{Digest, Sha256};

#[derive(Serialize)]
struct SemanticEvent {
    id: String,
    pubkey: String,
    created_at: i64,
    kind: u16,
    tags: Vec<Vec<String>>,
    content: String,
    sig: String,
}

#[derive(Serialize)]
struct Vector {
    bytes_hex: String,
    bytes_sha256: String,
}

#[derive(Serialize)]
struct Vectors {
    schema_version: u32,
    note: &'static str,
    semantic_event: SemanticEvent,
    formats: BTreeMap<&'static str, Vector>,
}

fn main() {
    let event = NostrEvent {
        id: std::array::from_fn(|index| index as u8),
        pubkey: std::array::from_fn(|index| (index + 32) as u8),
        created_at: 1_700_000_123,
        kind: 30_023,
        tags: vec![
            vec![
                "e".into(),
                hex::encode([0xab; 32]),
                "wss://relay.example".into(),
            ],
            vec!["custom".into(), "DEADBEEF".into(), "deadbeef".into()],
            vec![],
        ],
        content: "Hello, Nostr 🌍".into(),
        sig: std::array::from_fn(|index| (index + 64) as u8),
    };
    let semantic_event = SemanticEvent {
        id: hex::encode(event.id),
        pubkey: hex::encode(event.pubkey),
        created_at: event.created_at,
        kind: event.kind,
        tags: event.tags.clone(),
        content: event.content.clone(),
        sig: hex::encode(event.sig),
    };
    let mut formats = BTreeMap::new();
    for &format in Format::all() {
        if format == Format::CapnProto {
            continue;
        }
        if !matches!(
            format.class(),
            FormatClass::NostrBaseline
                | FormatClass::InteroperableCandidate
                | FormatClass::StandardEnvelopeCustomProfile
        ) {
            continue;
        }
        let bytes = stats::serialize(&event, format);
        assert_eq!(event, stats::deserialize(&bytes, format).unwrap());
        formats.insert(
            format.config_key(),
            Vector {
                bytes_hex: hex::encode(&bytes),
                bytes_sha256: hex::encode(Sha256::digest(&bytes)),
            },
        );
    }
    fs::create_dir_all("vectors").unwrap();
    let messages = [
        (
            "publish",
            binostr::protocol::Message::Publish(event.clone()),
            serde_json::json!(["EVENT", binostr::event::NostrEventJson::from(&event)]),
        ),
        (
            "delivery",
            binostr::protocol::Message::Event("sub".into(), event.clone()),
            serde_json::json!(["EVENT", "sub", binostr::event::NostrEventJson::from(&event)]),
        ),
        (
            "request",
            binostr::protocol::Message::Req("sub".into(), vec![Default::default()]),
            serde_json::json!(["REQ", "sub", {}]),
        ),
        (
            "ok",
            binostr::protocol::Message::Ok(event.id_hex(), true, String::new()),
            serde_json::json!(["OK", event.id_hex(), true, ""]),
        ),
        (
            "eose",
            binostr::protocol::Message::Eose("sub".into()),
            serde_json::json!(["EOSE", "sub"]),
        ),
        (
            "close",
            binostr::protocol::Message::Close("sub".into()),
            serde_json::json!(["CLOSE", "sub"]),
        ),
        (
            "auth_challenge",
            binostr::protocol::Message::AuthChallenge("nonce".into()),
            serde_json::json!(["AUTH", "nonce"]),
        ),
        (
            "auth_event",
            binostr::protocol::Message::Auth(event.clone()),
            serde_json::json!(["AUTH", binostr::event::NostrEventJson::from(&event)]),
        ),
        (
            "count",
            binostr::protocol::Message::Count("count".into(), vec![Default::default()]),
            serde_json::json!(["COUNT", "count", {}]),
        ),
        (
            "count_result",
            binostr::protocol::Message::CountResult(
                "count".into(),
                binostr::protocol::CountResponse {
                    count: 7,
                    approximate: None,
                },
            ),
            serde_json::json!(["COUNT", "count", {"count": 7}]),
        ),
        (
            "neg_open",
            binostr::protocol::Message::NegOpen(
                "sync".into(),
                Default::default(),
                binostr::protocol::NegPayload::new(vec![0x61, 0, 0xff], false),
            ),
            serde_json::json!(["NEG-OPEN", "sync", {}, "6100ff"]),
        ),
        (
            "neg_msg_raw",
            binostr::protocol::Message::NegMsg(
                "sync".into(),
                binostr::protocol::NegPayload::new(vec![0x61, 0, 0xff], true),
            ),
            serde_json::json!(["NEG-MSG", "sync", {"$binary_hex": "6100ff"}]),
        ),
        (
            "neg_close",
            binostr::protocol::Message::NegClose("sync".into()),
            serde_json::json!(["NEG-CLOSE", "sync"]),
        ),
    ];
    let mut transport = BTreeMap::new();
    for (name, message, expected) in messages {
        let mut wires = BTreeMap::new();
        for format in [Format::Json, Format::CborPacked, Format::MessagePack] {
            if name == "neg_msg_raw" && format == Format::Json {
                continue;
            }
            let bytes = binostr::protocol::encode(&message, format).unwrap();
            wires.insert(format.config_key(), serde_json::json!({"bytes_hex": hex::encode(&bytes), "bytes_sha256": hex::encode(Sha256::digest(&bytes))}));
        }
        transport.insert(
            name,
            serde_json::json!({"expected": expected, "formats": wires}),
        );
    }
    fs::write(
        "vectors/transport-v1.json",
        serde_json::to_vec_pretty(&serde_json::json!({"schema_version": 1, "messages": transport}))
            .unwrap(),
    )
    .unwrap();
    fs::write(
        "vectors/interop-v1.json",
        serde_json::to_vec_pretty(&Vectors {
            schema_version: 1,
            note: "Cryptographic bytes are deterministic fixtures, not a valid signed event.",
            semantic_event,
            formats,
        })
        .unwrap(),
    )
    .unwrap();
    println!("Wrote vectors/interop-v1.json");
}
