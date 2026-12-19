use super::{auth, dataset, session, socket, workload};
use binostr::{
    protocol::{Filter, Message},
    stats::Format,
};
use futures_util::SinkExt;
use socket::{Compression, Result};

async fn run(
    name: &str,
    format: Format,
    mode: Compression,
    count: usize,
) -> Result<serde_json::Value> {
    let case = workload::Case::new(name, count)?;
    let store = case.initial(true)?;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let url = format!("ws://{}/", listener.local_addr()?);
    let peer = tokio::spawn(async move {
        let shared = std::sync::Arc::new(super::shared::Shared::new(store));
        let expected: std::collections::BTreeSet<_> = case.events.iter().map(|e| e.id).collect();
        let traffic =
            super::lifecycle::serve(&listener, format, mode, &case, shared.clone()).await?;
        let actual: std::collections::BTreeSet<_> = shared
            .snapshot(&[Filter::default()])
            .0
            .iter()
            .map(|e| e.id)
            .collect();
        if actual != expected {
            return Err::<_, socket::Error>(
                "final relay store differs from independent oracle".into(),
            );
        }
        Ok(traffic)
    });
    let mut result = tokio::time::timeout(
        std::time::Duration::from_secs(15),
        session::client_case(&url, format, mode, count, name),
    )
    .await??;
    peer.await??;
    if result["outcome"] == "pending_store_oracle" {
        result["outcome"] = "success".into();
    }
    Ok(result)
}

#[tokio::test]
async fn full_sync_converges_and_hex_raw_preserve_library_exchange() {
    let mut transcript = None;
    for format in session::FORMATS {
        for mode in Compression::ALL {
            for payload in ["hex", "raw"] {
                if payload == "raw" && format == Format::Json {
                    continue;
                }
                let result = run(&format!("sync:50:{payload}"), format, mode, 256)
                    .await
                    .unwrap();
                assert_eq!(result["sync"]["upload_events"], 64);
                assert_eq!(result["sync"]["download_events"], 64);
                assert_eq!(result["sync"]["validated_union_events"], 256);
                let messages = result["sync"]["library_messages_hex"].clone();
                assert!(!messages.as_array().unwrap().is_empty());
                if let Some(expected) = &transcript {
                    assert_eq!(&messages, expected);
                } else {
                    transcript = Some(messages);
                }
            }
        }
    }
    for (overlap, count) in [(0, 0), (0, 9), (90, 20), (99, 100), (100, 7)] {
        let result = run(
            &format!("sync:{overlap}:hex"),
            Format::Json,
            Compression::Off,
            count,
        )
        .await
        .unwrap();
        assert_eq!(result["sync"]["validated_union_events"], count);
    }
}

#[tokio::test]
async fn auth_binds_kind_time_url_and_connection_challenge_count_excludes_auth() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("ws://{}/", listener.local_addr().unwrap());
    let auth_url = url.clone();
    let peer = tokio::spawn(async move {
        let (ws, _) = socket::accept_profile(&listener, Compression::Off, None)
            .await
            .unwrap();
        session::relay_with(ws, Format::Json, Default::default(), Some(auth_url), false).await
    });
    let (mut ws, _) = socket::connect_profile(&url, Compression::Off, None)
        .await
        .unwrap();
    let Message::AuthChallenge(challenge) =
        session::receive(&mut ws, Format::Json).await.unwrap().0
    else {
        panic!("AUTH missing");
    };
    session::send(
        &mut ws,
        Format::Json,
        &Message::Count("count".into(), vec![Filter::default()]),
    )
    .await
    .unwrap();
    assert!(matches!(
        session::receive(&mut ws, Format::Json).await.unwrap().0,
        Message::Closed(_, _)
    ));
    for (kind, timestamp, relay, nonce) in [
        (1, auth::now(), url.as_str(), challenge.as_str()),
        (22242, auth::now() - 601, url.as_str(), challenge.as_str()),
        (22242, auth::now(), "ws://wrong/", challenge.as_str()),
        (22242, auth::now(), url.as_str(), "old-challenge"),
    ] {
        let event = dataset::signed(
            dataset::SEED,
            999,
            kind,
            String::new(),
            vec![
                vec!["relay".into(), relay.into()],
                vec!["challenge".into(), nonce.into()],
            ],
            timestamp,
        );
        session::send(&mut ws, Format::Json, &Message::Auth(event))
            .await
            .unwrap();
        assert!(matches!(
            session::receive(&mut ws, Format::Json).await.unwrap().0,
            Message::Ok(_, false, _)
        ));
    }
    let event = auth::event(&url, &challenge);
    session::send(&mut ws, Format::Json, &Message::Auth(event))
        .await
        .unwrap();
    assert!(matches!(
        session::receive(&mut ws, Format::Json).await.unwrap().0,
        Message::Ok(_, true, _)
    ));
    session::send(
        &mut ws,
        Format::Json,
        &Message::Count("count".into(), vec![Filter::default()]),
    )
    .await
    .unwrap();
    assert!(
        matches!(session::receive(&mut ws, Format::Json).await.unwrap().0, Message::CountResult(_, count) if count.count == 0)
    );
    ws.send(yawc::Frame::close(yawc::close::CloseCode::Normal, b""))
        .await
        .unwrap();
    assert_eq!(ws.next_frame().await.unwrap().opcode(), yawc::OpCode::Close);
    peer.await.unwrap().unwrap();
    for format in session::FORMATS {
        for mode in Compression::ALL {
            run("auth_count", format, mode, 3).await.unwrap();
        }
    }
}

#[tokio::test]
async fn concurrent_live_recipients_and_reconnect_catchup_remain_validated() {
    for format in session::FORMATS {
        for mode in Compression::ALL {
            let live = run("live:16:10", format, mode, 4).await.unwrap();
            assert_eq!(live["validated_deliveries"], 44);
            assert_eq!(live["validated_unique_events"], 4);
            let reconnect = run("reconnect", format, mode, 4).await.unwrap();
            assert_eq!(reconnect["validated_unique_events"], 4);
            assert!(reconnect["duplicate_deliveries"].as_u64().unwrap() >= 2);
            let idle = run("reconnect:idle", format, mode, 4).await.unwrap();
            assert_eq!(idle["validated_unique_events"], 4);
            let sync = run("reconnect:sync", format, mode, 4).await.unwrap();
            assert_eq!(sync["converged_union_events"], 4);
            assert_eq!(sync["abandoned_state_rejected"], true);
            if format != Format::Json {
                let raw = run("reconnect:sync:raw", format, mode, 4).await.unwrap();
                assert_eq!(raw["converged_union_events"], 4);
                assert_eq!(raw["abandoned_state_rejected"], true);
            }
        }
    }
}

#[tokio::test]
async fn stalled_real_subscriber_reports_lag_instead_of_silent_loss() {
    let case = workload::Case::new("live:1", 256).unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("ws://{}/", listener.local_addr().unwrap());
    let peer = tokio::spawn(async move {
        super::lifecycle::serve(
            &listener,
            Format::Json,
            Compression::Off,
            &case,
            std::sync::Arc::new(super::shared::Shared::new(Default::default())),
        )
        .await
    });
    let (mut stalled, _) = socket::connect_profile(&url, Compression::Off, None)
        .await
        .unwrap();
    session::send(
        &mut stalled,
        Format::Json,
        &Message::Req(
            "stalled".into(),
            vec![Filter {
                limit: Some(0),
                ..Default::default()
            }],
        ),
    )
    .await
    .unwrap();
    assert_eq!(
        session::receive(&mut stalled, Format::Json)
            .await
            .unwrap()
            .0,
        Message::Eose("stalled".into())
    );
    let (mut publisher, _) = socket::connect_profile(&url, Compression::Off, None)
        .await
        .unwrap();
    for index in 0..256 {
        let event = dataset::signed(
            dataset::SEED,
            index,
            1,
            "x".repeat(64 << 10),
            Vec::new(),
            dataset::EPOCH,
        );
        session::send(&mut publisher, Format::Json, &Message::Publish(event))
            .await
            .unwrap();
        assert!(matches!(
            session::receive(&mut publisher, Format::Json)
                .await
                .unwrap()
                .0,
            Message::Ok(_, true, _)
        ));
    }
    super::lifecycle::close(&mut publisher).await.unwrap();
    tokio::time::timeout(std::time::Duration::from_secs(10), async {
        while session::receive(&mut stalled, Format::Json).await.is_ok() {}
        let error = peer
            .await
            .unwrap()
            .err()
            .expect("slow subscriber must fail visibly");
        assert!(error.to_string().contains("lag"), "{error}");
    })
    .await
    .unwrap();
}
