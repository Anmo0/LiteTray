//! The few pieces of a WebSocket client that listening takes: Sonar tells on one (`/sock`) when it
//! moved something by itself. Nothing is ever sent but the greeting and the answer to a ping.

use std::io::{BufRead, Error, ErrorKind, Read, Result};

/// This much of a message is kept. Its kind comes first; the rest can be long and isn't needed.
const KEEP: u64 = 4096;

#[derive(Debug, PartialEq)]
pub enum Frame {
    /// The start of a message.
    Text(Vec<u8>),
    /// To be answered with `pong`.
    Ping(Vec<u8>),
    Close,
    /// More of the last message, or something of no interest.
    Other,
}

pub fn greeting(host: &str, port: u16, path: &str, key: [u8; 16]) -> String {
    format!("GET {path} HTTP/1.1\r\nHost: {host}:{port}\r\nUser-Agent: LiteTray\r\nConnection: Upgrade\r\nUpgrade: websocket\r\nSec-WebSocket-Version: 13\r\nSec-WebSocket-Key: {}\r\n\r\n", base64(&key))
}

fn base64(b: &[u8; 16]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            out.push(if i <= c.len() { ABC[(n >> (18 - 6 * i)) as usize & 63] as char } else { '=' });
        }
    }
    out
}

/// One frame from the server, read to its end.
pub fn read_frame(r: &mut impl BufRead) -> Result<Frame> {
    let mut head = [0u8; 2];
    r.read_exact(&mut head)?;
    let mut n = (head[1] & 0x7f) as u64;
    if n == 126 {
        let mut b = [0u8; 2];
        r.read_exact(&mut b)?;
        n = u16::from_be_bytes(b) as u64;
    } else if n == 127 {
        let mut b = [0u8; 8];
        r.read_exact(&mut b)?;
        n = u64::from_be_bytes(b);
    }
    // Only a client masks what it sends.
    if head[1] & 0x80 != 0 {
        return Err(Error::new(ErrorKind::InvalidData, "masked"));
    }
    let mut data = Vec::new();
    r.by_ref().take(n.min(KEEP)).read_to_end(&mut data)?;
    let rest = n - data.len() as u64;
    if std::io::copy(&mut r.by_ref().take(rest), &mut std::io::sink())? != rest {
        return Err(Error::new(ErrorKind::UnexpectedEof, "cut off"));
    }
    Ok(match head[0] & 0x0f {
        1 => Frame::Text(data),
        8 => Frame::Close,
        9 => Frame::Ping(data),
        _ => Frame::Other,
    })
}

/// The answer to a ping with this in it. A client's frames are masked; a mask of zeros will do, as
/// this never leaves the PC.
pub fn pong(data: &[u8]) -> Vec<u8> {
    let data = &data[..data.len().min(125)];
    let mut f = vec![0x8a, 0x80 | data.len() as u8, 0, 0, 0, 0];
    f.extend_from_slice(data);
    f
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_of_every_length_follow_each_other() {
        let mut wire = vec![0x81, 2, b'h', b'i', 0x89, 1, b'!'];
        wire.extend([0x81, 126]);
        wire.extend(5000u16.to_be_bytes());
        wire.extend(vec![b'x'; 5000]);
        wire.extend([0x81, 127]);
        wire.extend(70_000u64.to_be_bytes());
        wire.extend(vec![b'y'; 70_000]);
        wire.extend([0x8a, 0, 0x88, 0]);
        let mut r = &wire[..];
        assert_eq!(read_frame(&mut r).unwrap(), Frame::Text(b"hi".to_vec()));
        assert_eq!(read_frame(&mut r).unwrap(), Frame::Ping(b"!".to_vec()));
        assert_eq!(read_frame(&mut r).unwrap(), Frame::Text(vec![b'x'; 4096]));
        assert_eq!(read_frame(&mut r).unwrap(), Frame::Text(vec![b'y'; 4096]));
        assert_eq!(read_frame(&mut r).unwrap(), Frame::Other);
        assert_eq!(read_frame(&mut r).unwrap(), Frame::Close);
        assert!(read_frame(&mut r).is_err());
    }

    #[test]
    fn a_cut_off_frame_is_an_error() {
        for wire in [&[0x81u8][..], &[0x81, 5, b'a'], &[0x81, 126, 1], &[0x81, 0x82, 0, 0, 0, 0, 1, 2]] {
            assert!(read_frame(&mut &wire[..]).is_err(), "{wire:?}");
        }
    }

    #[test]
    fn the_greeting_and_the_answer_to_a_ping() {
        // The example key of RFC 6455.
        assert!(greeting("127.0.0.1", 5, "/sock", *b"the sample nonce").contains("Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n"));
        assert_eq!(pong(b"ab"), [0x8a, 0x82, 0, 0, 0, 0, b'a', b'b']);
    }
}
