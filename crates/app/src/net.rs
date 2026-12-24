//! HTTPS GET for the update check (WinHTTP, built into Windows). Certificates are checked
//! normally, redirects are followed (GitHub downloads redirect to its file host), and the
//! system proxy settings are used. Only a generic User-Agent is sent.

use litetray_core::lang::{fill, tr};
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Networking::WinHttp::*;

/// GETs `url` (https only). Ok(body) for status 200.
pub fn get(url: &str, accept: &str, timeout_ms: i32) -> Result<Vec<u8>, String> {
    let rest = url.strip_prefix("https://").ok_or("only https is allowed")?;
    let (host, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    unsafe {
        let session = WinHttpOpen(w!("LiteTray-Updater"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0);
        if session.is_null() {
            return Err("WinHTTP unavailable".into());
        }
        let _ = WinHttpSetTimeouts(session, timeout_ms, timeout_ms, timeout_ms, timeout_ms);
        let out = (|| {
            let conn = WinHttpConnect(session, &HSTRING::from(host), INTERNET_DEFAULT_HTTPS_PORT, 0);
            if conn.is_null() {
                return Err(fill("can't reach {}", &[&host]));
            }
            let req = WinHttpOpenRequest(conn, w!("GET"), &HSTRING::from(path), PCWSTR::null(), PCWSTR::null(), std::ptr::null(), WINHTTP_FLAG_SECURE);
            let result = (|| {
                if req.is_null() {
                    return Err(tr("request failed").to_string());
                }
                let headers: Vec<u16> = format!("Accept: {accept}\r\n").encode_utf16().collect();
                let _ = WinHttpAddRequestHeaders(req, &headers, WINHTTP_ADDREQ_FLAG_ADD);
                WinHttpSendRequest(req, None, None, 0, 0, 0).map_err(|e| fill("no connection ({})", &[&e]))?;
                WinHttpReceiveResponse(req, std::ptr::null_mut()).map_err(|e| fill("no reply ({})", &[&e]))?;
                let mut code: u32 = 0;
                let mut size = 4u32;
                WinHttpQueryHeaders(req, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, PCWSTR::null(), Some(&mut code as *mut u32 as _), &mut size, std::ptr::null_mut())
                    .map_err(|e| fill("bad reply ({})", &[&e]))?;
                if code != 200 {
                    return Err(format!("HTTP {code}"));
                }
                let mut body = Vec::new();
                let mut buf = vec![0u8; 64 * 1024];
                loop {
                    let mut n = 0u32;
                    WinHttpReadData(req, buf.as_mut_ptr() as _, buf.len() as u32, &mut n).map_err(|e| fill("download cut off ({})", &[&e]))?;
                    if n == 0 {
                        break;
                    }
                    body.extend_from_slice(&buf[..n as usize]);
                    if body.len() > 64 * 1024 * 1024 {
                        return Err(tr("download too large").into());
                    }
                }
                Ok(body)
            })();
            if !req.is_null() {
                let _ = WinHttpCloseHandle(req);
            }
            let _ = WinHttpCloseHandle(conn);
            result
        })();
        let _ = WinHttpCloseHandle(session);
        out
    }
}
