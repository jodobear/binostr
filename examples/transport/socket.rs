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
        let options = Options::default()
            .with_limits(2 << 20, 2 << 20)
            .with_no_delay()
            .with_utf8()
            .with_backpressure_boundary(2 << 20);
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

pub async fn connect(
    url: &str,
    compression: Compression,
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
    let ws = WebSocket::handshake(url.parse()?, tap, compression.options()).await?;
    compression.verify(&stats)?;
    Ok((ws, stats))
}

pub async fn accept(
    listener: &TcpListener,
    compression: Compression,
) -> Result<(WebSocket<HttpStream>, Observations)> {
    let (socket, _) = listener.accept().await?;
    let (tap, stats) = Tap::new(socket)?;
    let (tx, rx) = oneshot::channel();
    let sender = Arc::new(Mutex::new(Some(tx)));
    let service = hyper::service::service_fn(move |mut request| {
        let sender = sender.clone();
        async move {
            let (response, upgrade) =
                WebSocket::upgrade_with_options(&mut request, compression.options())?;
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
