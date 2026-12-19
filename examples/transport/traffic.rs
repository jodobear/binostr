//! Bounded inspection of actual TCP bytes, not a WebSocket implementation.

use bytes::BytesMut;
use serde::Serialize;
use std::{
    io,
    pin::Pin,
    sync::{Arc, Mutex},
    task::{Context, Poll},
};
use tokio::{
    io::{AsyncRead, AsyncWrite, ReadBuf},
    net::TcpStream,
};

#[derive(Default, Serialize)]
pub struct Direction {
    pub bytes: u64,
    pub handshake: Option<String>,
    pub frames: u64,
    pub compressed_frames: u64,
    pub data_messages: u64,
    pub payload_bytes: u64,
    pub error: Option<String>,
    #[serde(skip)]
    pending: BytesMut,
    #[serde(skip)]
    pub samples: Vec<(bool, Vec<u8>)>,
    #[serde(skip)]
    pub capture_samples: bool,
}

impl Direction {
    fn observe(&mut self, data: &[u8]) {
        self.bytes += data.len() as u64;
        if self.error.is_some() {
            return;
        }
        if self.pending.len() + data.len() > 4 << 20 {
            self.error = Some("inspection buffer limit".into());
            self.pending.clear();
            return;
        }
        self.pending.extend_from_slice(data);
        if self.handshake.is_none() {
            let Some(end) = self.pending.windows(4).position(|v| v == b"\r\n\r\n") else {
                return;
            };
            self.handshake = Some(String::from_utf8_lossy(&self.pending.split_to(end + 4)).into());
        }
        while self.pending.len() >= 2 {
            let first = self.pending[0];
            // Yawc 0.5.0 accepts RSV1 on control/continuation frames.
            // Reject at the observed byte boundary, before its decoder sees them.
            if first & 0x40 != 0 && !matches!(first & 0x0f, 1 | 2) {
                self.error = Some("RSV1 is only valid on first data fragment".into());
                self.pending.clear();
                break;
            }
            let masked = self.pending[1] & 128 != 0;
            let short = self.pending[1] & 127;
            let extra = match short {
                126 => 2,
                127 => 8,
                _ => 0,
            };
            let header = 2 + extra + if masked { 4 } else { 0 };
            if self.pending.len() < header {
                break;
            }
            let len = match short {
                126 => u16::from_be_bytes(self.pending[2..4].try_into().unwrap()) as u64,
                127 => u64::from_be_bytes(self.pending[2..10].try_into().unwrap()),
                _ => short as u64,
            };
            if len > 2 << 20 {
                self.error = Some("observed frame exceeds limit".into());
                self.pending.clear();
                break;
            }
            if self.pending.len() < header + len as usize {
                break;
            }
            let frame = self.pending.split_to(header + len as usize);
            self.frames += 1;
            self.payload_bytes += len;
            self.compressed_frames += u64::from(first & 64 != 0);
            self.data_messages += u64::from(matches!(first & 15, 1 | 2));
            if self.capture_samples
                && (first & 15 == 1 || first & 15 == 2)
                && self.samples.len() < 4
            {
                let mut payload = frame[header..].to_vec();
                if masked {
                    let key = &frame[header - 4..header];
                    for (i, byte) in payload.iter_mut().enumerate() {
                        *byte ^= key[i % 4];
                    }
                }
                self.samples.push((first & 64 != 0, payload));
            }
        }
    }
}

#[derive(Default, Serialize)]
pub struct Traffic {
    pub local_addr: String,
    pub peer_addr: String,
    pub close_outcome: Option<String>,
    pub tx: Direction,
    pub rx: Direction,
}
pub type Observations = Arc<Mutex<Traffic>>;

pub struct Tap {
    socket: TcpStream,
    stats: Observations,
}
impl Tap {
    pub fn new(socket: TcpStream) -> io::Result<(Self, Observations)> {
        socket.set_nodelay(true)?;
        let stats = Arc::new(Mutex::new(Traffic {
            local_addr: socket.local_addr()?.to_string(),
            peer_addr: socket.peer_addr()?.to_string(),
            ..Default::default()
        }));
        Ok((
            Self {
                socket,
                stats: stats.clone(),
            },
            stats,
        ))
    }
}
impl AsyncRead for Tap {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let before = buf.filled().len();
        let result = Pin::new(&mut self.socket).poll_read(cx, buf);
        if matches!(result, Poll::Ready(Ok(()))) {
            let mut stats = self.stats.lock().unwrap();
            stats.rx.observe(&buf.filled()[before..]);
            if let Some(error) = &stats.rx.error {
                buf.set_filled(before);
                return Poll::Ready(Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    error.clone(),
                )));
            }
        }
        result
    }
}
impl AsyncWrite for Tap {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        let result = Pin::new(&mut self.socket).poll_write(cx, buf);
        if let Poll::Ready(Ok(n)) = result {
            self.stats.lock().unwrap().tx.observe(&buf[..n]);
        }
        result
    }
    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.socket).poll_flush(cx)
    }
    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.socket).poll_shutdown(cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn short_io_and_mask_do_not_duplicate_bytes() {
        let mut d = Direction {
            capture_samples: true,
            ..Default::default()
        };
        d.observe(b"HTTP/1.1 101 Switching Protocols\r\n\r\n");
        let frame = [0x81, 0x82, 1, 2, 3, 4, b'h' ^ 1, b'i' ^ 2];
        for byte in frame {
            d.observe(&[byte]);
        }
        assert_eq!(d.frames, 1);
        assert_eq!(d.payload_bytes, 2);
        assert_eq!(d.samples[0], (false, b"hi".to_vec()));
        assert_eq!(d.bytes, 44);
    }
}
