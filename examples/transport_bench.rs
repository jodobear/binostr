//! Controlled real-WebSocket benchmark endpoints. See docs/transport-profile.md.
#[path = "transport/auth.rs"]
mod auth;
#[cfg(test)]
#[path = "transport/checks.rs"]
mod checks;
#[path = "transport/dataset.rs"]
mod dataset;
#[path = "transport/encrypted.rs"]
mod encrypted;
#[path = "transport/lifecycle.rs"]
mod lifecycle;
#[path = "transport/reconcile.rs"]
mod reconcile;
#[path = "transport/resources.rs"]
mod resources;
#[path = "transport/session.rs"]
mod session;
#[path = "transport/shared.rs"]
mod shared;
#[path = "transport/socket.rs"]
mod socket;
#[path = "transport/traffic.rs"]
mod traffic;
#[path = "transport/workload.rs"]
mod workload;

use socket::{Compression, Result};

#[cfg(feature = "allocation-instrumentation")]
#[global_allocator]
static ALLOCATOR: &stats_alloc::StatsAlloc<std::alloc::System> = &stats_alloc::INSTRUMENTED_SYSTEM;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().collect();
    let role = args.get(1).map(String::as_str).unwrap_or("local");
    if role == "corpus" {
        use std::io::Write;
        let path = args.get(2).ok_or("missing corpus output path")?;
        let count = args.get(3).ok_or("missing corpus count")?.parse()?;
        let case = workload::Case::new("mixed", count)?;
        let file = std::fs::File::create(path)?;
        let mut writer = flate2::GzBuilder::new()
            .mtime(0)
            .write(file, flate2::Compression::default());
        for event in &case.events {
            binostr::validation::validate(event, &Default::default())?;
            let bytes = binostr::proto::string::serialize(event);
            let mut length = Vec::new();
            prost::encoding::encode_varint(bytes.len() as u64, &mut length);
            writer.write_all(&length)?;
            writer.write_all(&bytes)?;
        }
        writer.finish()?;
        println!(
            "{}",
            serde_json::json!({"events": count, "seed": dataset::SEED,
            "epoch": dataset::EPOCH, "id_sha256": dataset::fingerprint(&case.events),
            "generator": "shared signed mixed transport fixtures", "source": "synthetic"})
        );
        return Ok(());
    }
    if role == "path_probe" {
        use binostr::{
            protocol::{Filter, Message},
            stats::Format,
        };
        use std::io::Read;
        let url = args.get(2).ok_or("missing URL")?;
        let (mut ws, _) = socket::connect_profile(url, Compression::Off, None).await?;
        session::send(
            &mut ws,
            Format::Json,
            &Message::Count("path".into(), vec![Filter::default()]),
        )
        .await?;
        if !matches!(
            session::receive(&mut ws, Format::Json).await?.0,
            Message::CountResult(id, count) if id == "path" && count.count == 0 && count.approximate != Some(true)
        ) {
            return Err("path probe COUNT failed".into());
        }
        println!(
            "{}",
            serde_json::json!({"ready": "established WebSocket, COUNT validated"})
        );
        std::io::stdin().read_exact(&mut [0u8])?;
        session::send(
            &mut ws,
            Format::Json,
            &Message::Count("path".into(), vec![Filter::default()]),
        )
        .await?;
        let reply = tokio::time::timeout(
            std::time::Duration::from_secs(3),
            session::receive(&mut ws, Format::Json),
        )
        .await??
        .0;
        if !matches!(reply, Message::CountResult(id, count) if id == "path" && count.count == 0 && count.approximate != Some(true))
        {
            return Err("path probe COUNT failed".into());
        }
        lifecycle::close(&mut ws).await?;
        return Ok(());
    }
    if role == "fixtures" {
        let count = args.get(2).ok_or("missing count")?.parse()?;
        let case = workload::Case::new(
            args.get(3).map(String::as_str).unwrap_or("publish_fetch"),
            count,
        )?;
        let events = if case.overlap.is_some() {
            case.initial(true)?.select(&[Default::default()])
        } else {
            case.events
        };
        for event in &events {
            println!(
                "{}",
                serde_json::to_string(&binostr::event::NostrEventJson::from(event))?
            );
        }
        return Ok(());
    }
    if role == "relay" || role == "client" {
        let address = args.get(2).ok_or("missing bind address or ws:// URL")?;
        let format = session::FORMATS
            .into_iter()
            .find(|f| Some(f.short_name()) == args.get(3).map(String::as_str))
            .ok_or("codec must be json, cbor_packed or msgpack")?;
        let compression = Compression::ALL
            .into_iter()
            .find(|c| Some(c.name()) == args.get(4).map(String::as_str))
            .ok_or("compression must be off, takeover or reset")?;
        let warmup_seconds: u64 = args
            .get(7)
            .map(|value| value.parse())
            .transpose()?
            .unwrap_or(0);
        if role == "client" {
            let count = args.get(5).map(|n| n.parse()).transpose()?.unwrap_or(16);
            let case = args.get(6).map(String::as_str).unwrap_or("publish_fetch");
            if warmup_seconds > 0 {
                lifecycle::warmup(
                    address,
                    format,
                    compression,
                    warmup_seconds,
                    case.ends_with(":raw"),
                )
                .await?;
            }
            let mut report =
                session::client_case(address, format, compression, count, case).await?;
            if report["process_scope"].is_null() {
                report["process_scope"] = "client".into();
            }
            report["runtime_workers"] = 1.into();
            report["warmup_seconds"] = warmup_seconds.into();
            println!("{}", serde_json::to_string(&report)?);
        } else {
            let case = workload::Case::new(
                args.get(5).map(String::as_str).unwrap_or("publish_fetch"),
                args.get(6).map(|n| n.parse()).transpose()?.unwrap_or(16),
            )?;
            if case.raw && format == binostr::stats::Format::Json {
                return Err("JSON raw unsupported".into());
            }
            let shared = std::sync::Arc::new(shared::Shared::new(case.initial(true)?));
            let listener = tokio::net::TcpListener::bind(address).await?;
            println!(
                "{}",
                serde_json::json!({"ready": listener.local_addr()?.to_string()})
            );
            if warmup_seconds > 0 {
                let (ws, _) = socket::accept_profile(
                    &listener,
                    compression,
                    session::raw_profile(format, case.raw),
                )
                .await?;
                session::relay(ws, format).await?;
            }
            let measured = resources::Measurement::start();
            let traffic =
                lifecycle::serve(&listener, format, compression, &case, shared.clone()).await?;
            let connections = traffic.len();
            let resources = measured.finish();
            let mut values: Vec<_> = traffic
                .iter()
                .map(|t| serde_json::to_value(&*t.lock().unwrap()))
                .collect::<std::result::Result<_, _>>()?;
            let traffic = if connections == 1 {
                values.remove(0)
            } else {
                values.into()
            };
            println!(
                "{}",
                serde_json::json!({"role": "relay", "resources": resources, "traffic": traffic, "connections": connections, "store": shared.summary()})
            );
        }
        return Ok(());
    }
    if role != "local" {
        return Err("usage: transport_bench local [count] | relay <bind> <codec> <compression> [case] [count] [warmup-seconds] | client <url> <codec> <compression> [count] [case] [warmup-seconds] | fixtures <count> [case] | path_probe <url>".into());
    }
    let count = args.get(2).map(|n| n.parse()).transpose()?.unwrap_or(16);
    for format in session::FORMATS {
        for compression in Compression::ALL {
            let mut result = session::loopback(format, compression, count).await?;
            result["process_scope"] = "combined client and relay, diagnostic only".into();
            println!("{}", serde_json::to_string(&result)?);
        }
    }
    Ok(())
}
