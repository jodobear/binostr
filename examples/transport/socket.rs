//! Real TCP/HTTP upgrade; WebSocket framing and DEFLATE belong to Yawc.

use super::traffic::{Observations, Tap};
use std::sync::{Arc, Mutex};
use tokio::{
    net::{TcpListener, TcpStream},
    sync::oneshot,
};
use yawc::{HttpStream, Options, WebSocket};

pub type Error = Box<dyn std::error::Error + Send + Sync>;
pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Compression {
    Off,
    Takeover,
    Reset,
}
impl Compression {
    pub const ALL: [Self; 3] = [Self::Off, Self::Takeover, Self::Reset];
    pub fn name(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Takeover => "takeover",
            Self::Reset => "reset",
        }
    }
    fn options(self) -> Options {
        let limit = binostr::protocol::MAX_MESSAGE_BYTES;
        let options = Options::default()
            .with_limits(limit, limit)
            .with_no_delay()
            .with_utf8()
            .with_backpressure_boundary(limit);
        match self {
            Self::Off => options.without_compression(),
            Self::Takeover => options
                .with_balanced_compression()
                .with_compression_threshold(0),
            Self::Reset => options
                .with_balanced_compression()
                .with_compression_threshold(0)
                .client_no_context_takeover()
                .server_no_context_takeover(),
        }
    }
    pub fn verify(self, stats: &Observations) -> Result<()> {
        let guard = stats.lock().unwrap();
        let response = guard
            .rx
            .handshake
            .as_deref()
            .ok_or("missing response")?
            .to_lowercase();
        let header = response
            .lines()
            .find(|line| line.starts_with("sec-websocket-extensions:"));
        match self {
            Self::Off if header.is_some() => {
                return Err("unexpected compression negotiation".into())
            }
            Self::Off => {}
            mode => {
                let header = header.ok_or("permessage-deflate not negotiated")?;
                if !header.contains("permessage-deflate") {
                    return Err("wrong extension".into());
                }
                let reset = mode == Self::Reset;
                if header.contains("client_no_context_takeover") != reset
                    || header.contains("server_no_context_takeover") != reset
                {
                    return Err("context takeover negotiation differs from requested mode".into());
                }
            }
        }
        Ok(())
    }
}

pub async fn connect_profile(
    url: &str,
    compression: Compression,
    profile: Option<&str>,
) -> Result<(WebSocket<Tap>, Observations)> {
    let parsed: hyper::Uri = url.parse()?;
    if parsed.scheme_str() != Some("ws") {
        return Err("only ws:// supported".into());
    }
    let stream = TcpStream::connect((
        parsed.host().ok_or("missing host")?,
        parsed.port_u16().unwrap_or(80),
    ))
    .await?;
    let (tap, stats) = Tap::new(stream)?;
    let mut request = yawc::HttpRequest::builder();
    if let Some(profile) = profile {
        request = request.header("sec-websocket-protocol", profile);
    }
    let ws = WebSocket::handshake_with_request(url.parse()?, tap, compression.options(), request)
        .await?;
    compression.verify(&stats)?;
    if let Some(profile) = profile {
        let header = format!("sec-websocket-protocol: {profile}");
        if !stats
            .lock()
            .unwrap()
            .rx
            .handshake
            .as_deref()
            .unwrap_or("")
            .to_lowercase()
            .lines()
            .any(|line| line == header)
        {
            return Err("binary profile not negotiated".into());
        }
    }
    Ok((ws, stats))
}

pub async fn accept_profile(
    listener: &TcpListener,
    compression: Compression,
    profile: Option<&'static str>,
) -> Result<(WebSocket<HttpStream>, Observations)> {
    let (socket, _) = listener.accept().await?;
    let (tap, stats) = Tap::new(socket)?;
    let (tx, rx) = oneshot::channel();
    let sender = Arc::new(Mutex::new(Some(tx)));
    let service = hyper::service::service_fn(move |mut request| {
        let sender = sender.clone();
        async move {
            let offered = request
                .headers()
                .get("sec-websocket-protocol")
                .and_then(|h| h.to_str().ok());
            if profile.is_some() && offered != profile {
                return Err(yawc::WebSocketError::InvalidUpgradeHeader);
            }
            let (mut response, upgrade) =
                WebSocket::upgrade_with_options(&mut request, compression.options())?;
            if let Some(profile) = profile {
                response.headers_mut().insert(
                    "sec-websocket-protocol",
                    profile.parse().expect("static profile token"),
                );
            }
            if let Some(tx) = sender.lock().unwrap().take() {
                tokio::spawn(async move {
                    let _ = tx.send(upgrade.await);
                });
            }
            Ok::<_, yawc::WebSocketError>(response)
        }
    });
    tokio::spawn(async move {
        let _ = hyper::server::conn::http1::Builder::new()
            .serve_connection(hyper_util::rt::TokioIo::new(tap), service)
            .with_upgrades()
            .await;
    });
    Ok((rx.await??, stats))
}
