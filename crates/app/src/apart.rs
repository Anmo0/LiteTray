//! HTTPS in a process of its own. Windows' HTTPS brings a dozen libraries that never leave a process
//! again, for a request once a day or once a start; so LiteTray starts itself for the one request
//! (`serve`), reads the answer from its output, and all of that goes with it.

use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};

const GET: &str = "--get";
const GG: &str = "--gg";
/// Set for that process when LiteTray speaks Arabic, so an error comes back in the right language.
const ARABIC: &str = "LITETRAY_ARABIC";
const NO_WINDOW: u32 = 0x0800_0000;

/// `net::get` in a process of its own.
pub fn get(url: &str, accept: &str, timeout_ms: i32) -> Result<Vec<u8>, String> {
    run(&[GET, &timeout_ms.to_string(), accept, url])
}

/// What GG's own (encrypted, self-signed) address on this PC answers.
pub fn ask_gg(host: &str, port: u16, path: &str) -> Option<String> {
    run(&[GG, host, &port.to_string(), path]).ok().map(|b| String::from_utf8_lossy(&b).into_owned())
}

fn run(args: &[&str]) -> Result<Vec<u8>, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut child = Command::new(exe);
    if litetray_core::lang::arabic() {
        child.env(ARABIC, "1");
    }
    let out = child.args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).creation_flags(NO_WINDOW).output().map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(out.stdout)
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

/// Runs the request this process was started for; its exit code. None: it wasn't.
pub fn serve(args: &[String]) -> Option<i32> {
    use std::io::Write;
    let args: Vec<&str> = args.iter().skip(1).map(String::as_str).collect();
    litetray_core::lang::set_arabic(std::env::var_os(ARABIC).is_some());
    let answer = match args[..] {
        [GET, timeout, accept, url] => crate::net::get(url, accept, timeout.parse().ok()?),
        [GG, host, port, path] => crate::sonar::ask_gg(host, port.parse().ok()?, path).map(String::into_bytes).ok_or_else(String::new),
        _ => return None,
    };
    Some(match answer {
        Ok(body) => std::io::stdout().write_all(&body).and_then(|_| std::io::stdout().flush()).is_err() as i32,
        Err(e) => {
            let _ = std::io::stderr().write_all(e.as_bytes());
            1
        }
    })
}
