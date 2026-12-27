//! Reads the replies of a plain HTTP/1.1 server on this PC (Sonar's) from a connection that stays
//! open. Asking twice a second over one connection costs a fraction of opening WinHTTP each time.

use std::io::{BufRead, Error, ErrorKind, Read, Result};

/// No reply of Sonar's comes near this.
const MOST: u64 = 16 * 1024 * 1024;

#[derive(Debug, PartialEq)]
pub struct Reply {
    pub code: u32,
    pub body: String,
    /// The server keeps the connection open for the next request.
    pub keep: bool,
}

/// The whole request. A PUT is sent without a body.
pub fn request_text(verb: &str, host: &str, port: u16, path: &str) -> String {
    let length = if verb == "GET" { "" } else { "Content-Length: 0\r\n" };
    format!("{verb} {path} HTTP/1.1\r\nHost: {host}:{port}\r\nUser-Agent: LiteTray\r\n{length}\r\n")
}

fn bad(what: &str) -> Error {
    Error::new(ErrorKind::InvalidData, what)
}

fn line(r: &mut impl BufRead) -> Result<String> {
    let mut l = Vec::new();
    r.by_ref().take(16 * 1024).read_until(b'\n', &mut l)?;
    if l.last() != Some(&b'\n') {
        return Err(Error::new(ErrorKind::UnexpectedEof, "cut off"));
    }
    Ok(String::from_utf8_lossy(&l).trim_end().to_string())
}

fn exactly(r: &mut impl BufRead, n: u64, into: &mut Vec<u8>) -> Result<()> {
    if into.len() as u64 + n > MOST {
        return Err(bad("too large"));
    }
    if r.by_ref().take(n).read_to_end(into)? as u64 != n {
        return Err(Error::new(ErrorKind::UnexpectedEof, "cut off"));
    }
    Ok(())
}

/// What follows the headers, when the bytes at hand hold all of them.
pub fn after_headers(reply: &[u8]) -> Option<&[u8]> {
    reply.windows(4).position(|w| w == b"\r\n\r\n").map(|i| &reply[i + 4..])
}

/// Reads the reply to a `ws::greeting`: whether the server took it.
pub fn switched(r: &mut impl BufRead) -> Result<bool> {
    let status = line(r)?;
    while !line(r)?.is_empty() {}
    Ok(status.split(' ').nth(1) == Some("101"))
}

/// One reply, read to its end so the next one can follow on the same connection.
pub fn read_reply(r: &mut impl BufRead) -> Result<Reply> {
    let status = line(r)?;
    let mut words = status.split(' ');
    let version = words.next().filter(|v| v.starts_with("HTTP/")).ok_or_else(|| bad("not HTTP"))?;
    let code: u32 = words.next().and_then(|c| c.parse().ok()).ok_or_else(|| bad("no status"))?;
    let (mut length, mut chunked, mut keep) = (None, false, version == "HTTP/1.1");
    loop {
        let l = line(r)?;
        if l.is_empty() {
            break;
        }
        let Some((name, value)) = l.split_once(':') else { continue };
        let value = value.trim().to_ascii_lowercase();
        match name.to_ascii_lowercase().as_str() {
            "content-length" => length = Some(value.parse::<u64>().map_err(|_| bad("bad length"))?),
            "transfer-encoding" => chunked = value.contains("chunked"),
            "connection" => keep = value != "close",
            _ => {}
        }
    }
    let mut body = Vec::new();
    if chunked {
        loop {
            let size = line(r)?;
            let n = u64::from_str_radix(size.split(';').next().unwrap_or("").trim(), 16).map_err(|_| bad("bad chunk"))?;
            if n == 0 {
                while !line(r)?.is_empty() {}
                break;
            }
            exactly(r, n, &mut body)?;
            line(r)?;
        }
    } else if let Some(n) = length {
        exactly(r, n, &mut body)?;
    } else if code != 204 && code != 304 {
        // It ends where the connection does.
        keep = false;
        r.by_ref().take(MOST).read_to_end(&mut body)?;
    }
    Ok(Reply { code, body: String::from_utf8_lossy(&body).into_owned(), keep })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(s: &str) -> Result<Reply> {
        read_reply(&mut s.as_bytes())
    }

    #[test]
    fn two_replies_follow_each_other_on_one_connection() {
        let mut r = "HTTP/1.1 200 OK\r\nContent-Length: 5\r\nServer: Kestrel\r\n\r\n[1,2]HTTP/1.1 404 Not Found\r\ncontent-length: 0\r\n\r\n".as_bytes();
        assert_eq!(read_reply(&mut r).unwrap(), Reply { code: 200, body: "[1,2]".into(), keep: true });
        assert_eq!(read_reply(&mut r).unwrap(), Reply { code: 404, body: String::new(), keep: true });
    }

    #[test]
    fn chunks_are_joined_and_read_to_the_end() {
        let mut r = "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n4\r\nabcd\r\nA;x=1\r\n0123456789\r\n0\r\n\r\nHTTP/1.1 204 No Content\r\n\r\n".as_bytes();
        assert_eq!(read_reply(&mut r).unwrap().body, "abcd0123456789");
        assert_eq!(read_reply(&mut r).unwrap(), Reply { code: 204, body: String::new(), keep: true });
    }

    #[test]
    fn a_closing_server_is_not_kept() {
        assert_eq!(read("HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: 2\r\n\r\nok").unwrap(), Reply { code: 200, body: "ok".into(), keep: false });
        assert_eq!(read("HTTP/1.1 200 OK\r\n\r\nall of it").unwrap(), Reply { code: 200, body: "all of it".into(), keep: false });
    }

    #[test]
    fn the_body_is_found_and_a_switch_is_told_from_a_refusal() {
        assert_eq!(after_headers(b"HTTP/1.1 200 OK\r\nDate: x\r\n\r\n[1]"), Some(&b"[1]"[..]));
        assert_eq!(after_headers(b"HTTP/1.1 200 OK\r\nDate: x\r\n"), None);
        let mut r = &b"HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\n\r\nxy"[..];
        assert!(switched(&mut r).unwrap() && r == b"xy");
        assert!(!switched(&mut &b"HTTP/1.1 404 Not Found\r\n\r\n"[..]).unwrap());
    }

    #[test]
    fn half_a_reply_is_an_error() {
        for s in ["", "HTTP/1.1 200 OK\r\nContent-Le", "HTTP/1.1 200 OK\r\nContent-Length: 9\r\n\r\nshort", "hello\r\n\r\n", "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n4\r\nab"] {
            assert!(read(s).is_err(), "{s:?}");
        }
    }

    #[test]
    fn a_put_says_it_has_no_body() {
        assert_eq!(request_text("PUT", "127.0.0.1", 80, "/a"), "PUT /a HTTP/1.1\r\nHost: 127.0.0.1:80\r\nUser-Agent: LiteTray\r\nContent-Length: 0\r\n\r\n");
        assert!(!request_text("GET", "127.0.0.1", 80, "/a").contains("Content-Length"));
    }
}
