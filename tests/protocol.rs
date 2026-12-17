use binostr::{
    protocol::{self, CountResponse, Filter, Message, NegPayload},
    stats::Format,
    validation, EventLoader,
};

const FORMATS: [Format; 3] = [Format::Json, Format::CborPacked, Format::MessagePack];

#[test]
fn signed_publish_delivery_and_control_messages_preserve_semantics() {
    let event = EventLoader::open("data/sample.pb.gz")
        .unwrap()
        .load_limited(1)
        .unwrap()
        .remove(0);
    let messages = [
        Message::Publish(event.clone()),
        Message::Event("sub".into(), event.clone()),
        Message::Req(
            "sub".into(),
            vec![Filter {
                ids: Some(vec![event.id_hex()]),
                ..Default::default()
            }],
        ),
        Message::Ok(event.id_hex(), true, String::new()),
        Message::Eose("sub".into()),
        Message::Close("sub".into()),
        Message::AuthChallenge("nonce".into()),
        Message::Auth(event.clone()),
        Message::Count("count".into(), vec![Filter::default()]),
        Message::CountResult(
            "count".into(),
            CountResponse {
                count: 1,
                approximate: None,
            },
        ),
        Message::NegOpen(
            "sync".into(),
            Filter::default(),
            NegPayload::new(vec![0x61, 0], false),
        ),
        Message::NegMsg("sync".into(), NegPayload::new(vec![0x61, 0], false)),
        Message::NegClose("sync".into()),
        Message::NegErr("sync".into(), "closed: unknown session".into()),
    ];
    for format in FORMATS {
        for expected in &messages {
            let encoded = protocol::encode(expected, format).unwrap();
            let decoded = protocol::decode(&encoded, format).unwrap();
            assert_eq!(&decoded, expected, "{}", format.name());
            if let Message::Publish(event) | Message::Event(_, event) = decoded {
                validation::validate(&event, &Default::default()).unwrap();
            }
            let mut trailing = encoded;
            trailing.push(0);
            assert!(protocol::decode(&trailing, format).is_err());
        }
    }
}

#[test]
fn raw_negentropy_is_native_binary_and_has_same_frame_budget() {
    for payload in [vec![0x61, 0xff, 0], vec![0x61], b"6162".to_vec()] {
        let message = Message::NegMsg("sync".into(), NegPayload::new(payload, true));
        assert!(protocol::encode(&message, Format::Json).is_err());
        for format in [Format::CborPacked, Format::MessagePack] {
            let bytes = protocol::encode(&message, format).unwrap();
            assert_eq!(protocol::decode(&bytes, format).unwrap(), message);
        }
    }
    for format in [Format::CborPacked, Format::MessagePack] {
        let too_big = Message::NegMsg("sync".into(), NegPayload::new(vec![0; 4097], true));
        assert!(protocol::encode(&too_big, format).is_err());
    }
}

#[test]
fn empty_id_list_does_not_become_unrestricted_query() {
    let event = EventLoader::open("data/sample.pb.gz")
        .unwrap()
        .load_limited(1)
        .unwrap()
        .remove(0);
    for format in FORMATS {
        let req = Message::Req(
            "sub".into(),
            vec![Filter {
                ids: Some(vec![]),
                ..Default::default()
            }],
        );
        let Message::Req(_, filters) =
            protocol::decode(&protocol::encode(&req, format).unwrap(), format).unwrap()
        else {
            panic!("REQ changed type");
        };
        assert!(!filters[0].matches(&event));
    }
}
