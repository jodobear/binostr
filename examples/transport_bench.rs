//! Controlled real-WebSocket benchmark endpoints. See docs/transport-profile.md.
#[path = "transport/auth.rs"]
mod auth;
#[cfg(test)]
#[path = "transport/checks.rs"]
mod checks;
#[path = "transport/dataset.rs"]
mod dataset;
#[path = "transport/reconcile.rs"]
mod reconcile;
#[path = "transport/resources.rs"]
mod resources;
#[path = "transport/session.rs"]
mod session;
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

#[tokio::main]
async fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().collect();
    let role = args.get(1).map(String::as_str).unwrap_or("local");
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
        if role == "client" {
            let count = args.get(5).map(|n| n.parse()).transpose()?.unwrap_or(16);
            let case = args.get(6).map(String::as_str).unwrap_or("publish_fetch");
            let mut report =
                session::client_case(address, format, compression, count, case).await?;
            report["process_scope"] = "client".into();
            println!("{}", serde_json::to_string(&report)?);
        } else {
            let case = workload::Case::new(
                args.get(5).map(String::as_str).unwrap_or("publish_fetch"),
                args.get(6).map(|n| n.parse()).transpose()?.unwrap_or(16),
            )?;
            if case.raw && format == binostr::stats::Format::Json {
                return Err("JSON raw unsupported".into());
            }
            let store = case.initial(true)?;
            let listener = tokio::net::TcpListener::bind(address).await?;
            println!(
                "{}",
                serde_json::json!({"ready": listener.local_addr()?.to_string()})
            );
            let measured = resources::Measurement::start();
            let (ws, traffic) = socket::accept_profile(
                &listener,
                compression,
                session::raw_profile(format, case.raw),
            )
            .await?;
            let auth_url = if case.auth {
                let guard = traffic.lock().unwrap();
                let request = guard.rx.handshake.as_deref().ok_or("missing request")?;
                let host = request
                    .lines()
                    .find_map(|line| {
                        line.to_lowercase()
                            .starts_with("host:")
                            .then(|| line[5..].trim())
                    })
                    .ok_or("missing host")?;
                let path = request.split_whitespace().nth(1).ok_or("missing path")?;
                Some(format!("ws://{host}{path}"))
            } else {
                None
            };
            session::relay_with(ws, format, store, auth_url, case.raw).await?;
            let resources = measured.finish();
            println!(
                "{}",
                serde_json::json!({"role": "relay", "resources": resources, "traffic": *traffic.lock().unwrap()})
            );
        }
        return Ok(());
    }
    if role != "local" {
        return Err("usage: transport_bench local [count] | relay <bind> <codec> <compression> | client <url> <codec> <compression> [count]".into());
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
