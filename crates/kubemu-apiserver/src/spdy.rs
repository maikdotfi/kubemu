//! A SPDY/3.1 server session, as much of it as client-go's `spdystream`
//! client uses (ADR 0021): the client opens streams (`SYN_STREAM`), the
//! server replies at once (`SYN_REPLY`), both sides send data frames and
//! half-close with `FIN`, pings are echoed, and `GOAWAY` ends it.
//! `spdystream` does no flow control, so neither does this: `SETTINGS` and
//! `WINDOW_UPDATE` are read and ignored.
//!
//! Header blocks are zlib streams (one per direction and connection)
//! primed with SPDY/3's dictionary, flushed after every block.

use std::collections::BTreeMap;
use std::io;
use std::sync::Arc;

use flate2::{Compress, Compression, Decompress, FlushCompress, FlushDecompress, Status};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, WriteHalf};
use tokio::sync::{Mutex, mpsc};

/// SPDY/3's header compression dictionary (from `spdystream`).
const DICTIONARY: &[u8] = include_bytes!("spdy-dictionary.bin");

const VERSION: u16 = 3;
const SYN_STREAM: u16 = 1;
const SYN_REPLY: u16 = 2;
const RST_STREAM: u16 = 3;
const PING: u16 = 6;
const GOAWAY: u16 = 7;
const HEADERS: u16 = 8;
const FLAG_FIN: u8 = 0x01;
/// `RST_STREAM` status: the stream is not wanted.
const CANCEL: u32 = 5;
/// Largest data frame sent.
const MAX_DATA: usize = 32 << 10;
/// Largest frame accepted.
const MAX_FRAME: usize = 16 << 20;

/// One stream a client opened.
#[derive(Debug)]
pub struct Stream {
    /// Lower-case names; the last value of a repeated name.
    pub headers: BTreeMap<String, String>,
    /// Data from the client; ends at its `FIN` or `RST_STREAM`, or when the
    /// connection goes.
    pub rx: mpsc::UnboundedReceiver<Vec<u8>>,
    pub tx: StreamWriter,
}

/// Sends on one stream.
#[derive(Clone, Debug)]
pub struct StreamWriter {
    id: u32,
    w: Arc<Writer>,
}

impl StreamWriter {
    pub async fn write(&self, data: &[u8]) -> io::Result<()> {
        for chunk in data.chunks(MAX_DATA) {
            self.w.data(self.id, chunk, false).await?;
        }
        Ok(())
    }

    /// Half-closes the stream (`FIN`).
    pub async fn close(&self) -> io::Result<()> {
        self.w.data(self.id, &[], true).await
    }

    /// Aborts the stream (`RST_STREAM`, `CANCEL`).
    pub async fn reset(&self) -> io::Result<()> {
        let mut b = self.id.to_be_bytes().to_vec();
        b.extend_from_slice(&CANCEL.to_be_bytes());
        self.w.control(RST_STREAM, 0, &b).await
    }
}

/// The write half of a session, shared by its streams.
#[derive(Clone, Debug)]
pub struct Session {
    w: Arc<Writer>,
}

impl Session {
    /// Sends `GOAWAY` and closes the connection's write half.
    pub async fn close(&self) {
        let _ = self.w.control(GOAWAY, 0, &[0; 8]).await;
        let mut io = self.w.io.lock().await;
        let _ = io.0.shutdown().await;
    }
}

struct Writer {
    /// The transport and the outgoing header compressor, locked together
    /// so header blocks reach the wire in compression order.
    io: Mutex<(Box<dyn AsyncWrite + Send + Unpin>, Compress)>,
}

impl std::fmt::Debug for Writer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("spdy::Writer")
    }
}

impl Writer {
    async fn data(&self, id: u32, data: &[u8], fin: bool) -> io::Result<()> {
        let mut f = Vec::with_capacity(8 + data.len());
        f.extend_from_slice(&(id & 0x7fff_ffff).to_be_bytes());
        f.push(if fin { FLAG_FIN } else { 0 });
        f.extend_from_slice(&(data.len() as u32).to_be_bytes()[1..]);
        f.extend_from_slice(data);
        let mut io = self.io.lock().await;
        io.0.write_all(&f).await?;
        io.0.flush().await
    }

    async fn control(&self, ty: u16, flags: u8, payload: &[u8]) -> io::Result<()> {
        let mut io = self.io.lock().await;
        io.0.write_all(&control_frame(ty, flags, payload)).await?;
        io.0.flush().await
    }

    /// `SYN_REPLY` with no headers.
    async fn reply(&self, id: u32) -> io::Result<()> {
        let mut io = self.io.lock().await;
        let block = compress_headers(&mut io.1, &[])?;
        let mut payload = id.to_be_bytes().to_vec();
        payload.extend_from_slice(&block);
        io.0.write_all(&control_frame(SYN_REPLY, 0, &payload))
            .await?;
        io.0.flush().await
    }
}

fn control_frame(ty: u16, flags: u8, payload: &[u8]) -> Vec<u8> {
    let mut f = Vec::with_capacity(8 + payload.len());
    f.extend_from_slice(&(0x8000 | VERSION).to_be_bytes());
    f.extend_from_slice(&ty.to_be_bytes());
    f.push(flags);
    f.extend_from_slice(&(payload.len() as u32).to_be_bytes()[1..]);
    f.extend_from_slice(payload);
    f
}

/// A header block: count, then length-prefixed names and values.
fn encode_headers(h: &[(&str, &str)]) -> Vec<u8> {
    let mut b = (h.len() as u32).to_be_bytes().to_vec();
    for (k, v) in h {
        for s in [k, v] {
            b.extend_from_slice(&(s.len() as u32).to_be_bytes());
            b.extend_from_slice(s.as_bytes());
        }
    }
    b
}

fn compress_headers(z: &mut Compress, h: &[(&str, &str)]) -> io::Result<Vec<u8>> {
    let input = encode_headers(h);
    let mut out = Vec::with_capacity(input.len() + 64);
    let mut pos = 0;
    loop {
        out.reserve(256);
        let before = z.total_in();
        z.compress_vec(&input[pos..], &mut out, FlushCompress::Sync)
            .map_err(io::Error::other)?;
        pos += (z.total_in() - before) as usize;
        // A sync flush is complete once all input is in and space is left.
        if pos == input.len() && out.len() < out.capacity() {
            return Ok(out);
        }
    }
}

fn new_compressor() -> io::Result<Compress> {
    let mut z = Compress::new(Compression::default(), true);
    z.set_dictionary(DICTIONARY).map_err(io::Error::other)?;
    Ok(z)
}

/// Inflates one header block of the connection's stream.
fn decompress_headers(z: &mut Decompress, block: &[u8]) -> io::Result<Vec<u8>> {
    let mut out = Vec::with_capacity(block.len() * 4 + 64);
    let mut pos = 0;
    loop {
        out.reserve(1024);
        let before = z.total_in();
        let r = z.decompress_vec(&block[pos..], &mut out, FlushDecompress::Sync);
        pos += (z.total_in() - before) as usize;
        match r {
            Ok(Status::StreamEnd) => return Ok(out),
            Ok(_) if pos == block.len() && out.len() < out.capacity() => return Ok(out),
            Ok(_) => {}
            Err(e) if e.needs_dictionary().is_some() => {
                z.set_dictionary(DICTIONARY).map_err(io::Error::other)?;
            }
            Err(e) => return Err(io::Error::other(e)),
        }
    }
}

fn take<'a>(b: &'a [u8], pos: &mut usize, len: usize) -> io::Result<&'a [u8]> {
    let s = b
        .get(*pos..*pos + len)
        .ok_or_else(|| io::Error::other("malformed SPDY header block"))?;
    *pos += len;
    Ok(s)
}

fn take_u32(b: &[u8], pos: &mut usize) -> io::Result<usize> {
    let v = take(b, pos, 4)?;
    Ok(u32::from_be_bytes([v[0], v[1], v[2], v[3]]) as usize)
}

fn parse_headers(b: &[u8]) -> io::Result<BTreeMap<String, String>> {
    let mut pos = 0;
    let n = take_u32(b, &mut pos)?;
    let mut out = BTreeMap::new();
    for _ in 0..n {
        let len = take_u32(b, &mut pos)?;
        let k = String::from_utf8_lossy(take(b, &mut pos, len)?).to_ascii_lowercase();
        let len = take_u32(b, &mut pos)?;
        let v = String::from_utf8_lossy(take(b, &mut pos, len)?).into_owned();
        // Repeated values are NUL-separated; the last one wins.
        out.insert(k, v.rsplit('\0').next().unwrap_or("").to_owned());
    }
    Ok(out)
}

/// Serves a SPDY/3.1 session on `io`: returns the write half and the
/// streams the client opens, in order. The channel closes when the client
/// goes away (EOF, error, `GOAWAY`).
pub fn serve<T>(io: T) -> io::Result<(Session, mpsc::UnboundedReceiver<Stream>)>
where
    T: AsyncRead + AsyncWrite + Send + 'static,
{
    let (mut r, w): (_, WriteHalf<T>) = tokio::io::split(io);
    let writer = Arc::new(Writer {
        io: Mutex::new((Box::new(w), new_compressor()?)),
    });
    let (new_tx, new_rx) = mpsc::unbounded_channel();
    let session = Session {
        w: Arc::clone(&writer),
    };
    tokio::spawn(async move {
        let mut inflate = Decompress::new(true);
        let mut streams: BTreeMap<u32, mpsc::UnboundedSender<Vec<u8>>> = BTreeMap::new();
        loop {
            let mut head = [0u8; 8];
            if r.read_exact(&mut head).await.is_err() {
                break;
            }
            let len = u32::from_be_bytes([0, head[5], head[6], head[7]]) as usize;
            if len > MAX_FRAME {
                break;
            }
            let flags = head[4];
            let mut payload = vec![0; len];
            if r.read_exact(&mut payload).await.is_err() {
                break;
            }
            if head[0] & 0x80 == 0 {
                let id = u32::from_be_bytes([head[0], head[1], head[2], head[3]]);
                if let Some(tx) = streams.get(&id) {
                    if !payload.is_empty() {
                        let _ = tx.send(payload);
                    }
                    if flags & FLAG_FIN != 0 {
                        streams.remove(&id);
                    }
                }
                continue;
            }
            let ty = u16::from_be_bytes([head[2], head[3]]);
            let id = payload
                .get(..4)
                .map(|b| u32::from_be_bytes([b[0] & 0x7f, b[1], b[2], b[3]]));
            match (ty, id) {
                (SYN_STREAM, Some(id)) if payload.len() >= 10 => {
                    let Ok(headers) = decompress_headers(&mut inflate, &payload[10..])
                        .and_then(|b| parse_headers(&b))
                    else {
                        break;
                    };
                    if writer.reply(id).await.is_err() {
                        break;
                    }
                    let (tx, rx) = mpsc::unbounded_channel();
                    if flags & FLAG_FIN == 0 {
                        streams.insert(id, tx);
                    }
                    let tx = StreamWriter {
                        id,
                        w: Arc::clone(&writer),
                    };
                    if new_tx.send(Stream { headers, rx, tx }).is_err() {
                        break;
                    }
                }
                (HEADERS, Some(_)) if payload.len() > 4 => {
                    // Keeps the zlib stream in step; the headers are unused.
                    if decompress_headers(&mut inflate, &payload[4..]).is_err() {
                        break;
                    }
                }
                (RST_STREAM, Some(id)) => {
                    streams.remove(&id);
                }
                (PING, Some(_)) => {
                    if writer.control(PING, 0, &payload).await.is_err() {
                        break;
                    }
                }
                (GOAWAY, _) => break,
                _ => {}
            }
        }
        // Dropping the senders ends every stream's data.
    });
    Ok((session, new_rx))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_blocks_round_trip_through_one_zlib_stream() {
        let mut c = new_compressor().unwrap();
        let mut d = Decompress::new(true);
        for h in [
            vec![
                ("streamtype", "error"),
                ("port", "8080"),
                ("requestid", "0"),
            ],
            vec![("streamtype", "data"), ("port", "8080"), ("requestid", "0")],
            vec![],
        ] {
            let block = compress_headers(&mut c, &h).unwrap();
            let got = parse_headers(&decompress_headers(&mut d, &block).unwrap()).unwrap();
            let want: BTreeMap<String, String> = h
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect();
            assert_eq!(got, want);
        }
    }
}
