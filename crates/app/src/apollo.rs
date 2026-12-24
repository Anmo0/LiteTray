//! Apollo (a Sunshine fork for game streaming) runs as the Windows service "ApolloService",
//! which starts its streaming host in the signed-in session with Apollo's own settings.
//! LiteTray starts and stops that service from a switch in the panel.
//!
//! Apollo installs the service to start with Windows, and only admins may start or stop it.
//! Turning the integration on runs one elevated step (one UAC prompt): the service starts
//! on demand from then on, and signed-in users may start and stop it. The switch then needs
//! no prompt.

use litetray_core::lang::{fill, tr};
use std::os::windows::process::CommandExt;
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
use windows::Win32::System::Services::*;
use windows::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;

const SERVICE: PCWSTR = w!("ApolloService");
const NAME: &str = "ApolloService";
/// Signed-in (interactive) users: start, stop, query status, read permissions.
const USER_ACE: &str = "(A;;RPWPLCRC;;;IU)";
const NO_WINDOW: u32 = 0x0800_0000;

struct Handle(SC_HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseServiceHandle(self.0);
        }
    }
}

/// Opens the service with `access`; the manager handle may close once the service is open.
fn open(access: u32) -> windows::core::Result<Handle> {
    unsafe {
        let scm = Handle(OpenSCManagerW(PCWSTR::null(), PCWSTR::null(), SC_MANAGER_CONNECT)?);
        Ok(Handle(OpenServiceW(scm.0, SERVICE, access)?))
    }
}

pub fn installed() -> bool {
    open(SERVICE_QUERY_STATUS).is_ok()
}

/// The service is running or on its way up.
pub fn running() -> bool {
    let Ok(h) = open(SERVICE_QUERY_STATUS) else { return false };
    let mut st = SERVICE_STATUS::default();
    unsafe { QueryServiceStatus(h.0, &mut st).is_ok() && matches!(st.dwCurrentState, SERVICE_RUNNING | SERVICE_START_PENDING) }
}

fn starts_with_windows() -> bool {
    let Ok(h) = open(SERVICE_QUERY_CONFIG) else { return false };
    unsafe {
        let mut need = 0u32;
        let _ = QueryServiceConfigW(h.0, None, 0, &mut need);
        if need == 0 {
            return false;
        }
        let mut buf = vec![0u64; (need as usize).div_ceil(8)];
        let cfg = buf.as_mut_ptr() as *mut QUERY_SERVICE_CONFIGW;
        QueryServiceConfigW(h.0, Some(cfg), need, &mut need).is_ok() && (*cfg).dwStartType == SERVICE_AUTO_START
    }
}

/// The one-time elevated step is done: this user may start and stop the service, and it no
/// longer starts with Windows.
pub fn ready() -> bool {
    open(SERVICE_START | SERVICE_STOP | SERVICE_QUERY_STATUS).is_ok() && !starts_with_windows()
}

/// The service's security descriptor with signed-in users allowed to start and stop it: the
/// user ACE goes at the end of the DACL (before a SACL, if there is one).
fn grant_sddl(sddl: &str) -> String {
    let sddl = sddl.trim();
    if sddl.contains(USER_ACE) {
        return sddl.to_string();
    }
    match sddl.find("S:") {
        Some(i) => format!("{}{USER_ACE}{}", &sddl[..i], &sddl[i..]),
        None => format!("{sddl}{USER_ACE}"),
    }
}

/// Runs the elevated step (shows UAC). Blocks until it ends; call off the UI thread.
pub fn setup() -> Result<(), String> {
    let out = std::process::Command::new("sc.exe").args(["sdshow", NAME]).creation_flags(NO_WINDOW).output().map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&out.stdout);
    let current = text.lines().map(str::trim).find(|l| l.starts_with("D:") || l.starts_with("O:")).ok_or(tr("couldn't read the service's permissions"))?;
    let params = format!("/c sc.exe config {NAME} start= demand && sc.exe sdset {NAME} \"{}\"", grant_sddl(current));
    crate::paths::log(&format!("apollo setup: {params}"));
    let params = HSTRING::from(params);
    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS,
        lpVerb: w!("runas"),
        lpFile: w!("cmd.exe"),
        lpParameters: PCWSTR(params.as_ptr()),
        nShow: SW_HIDE.0,
        ..Default::default()
    };
    unsafe {
        ShellExecuteExW(&mut info).map_err(|_| tr("administrator permission was not given").to_string())?;
        if info.hProcess.is_invalid() {
            return Err(tr("the setup step didn't start").into());
        }
        let mut code = 1u32;
        if WaitForSingleObject(info.hProcess, 30_000) == WAIT_OBJECT_0 {
            let _ = GetExitCodeProcess(info.hProcess, &mut code);
        }
        let _ = CloseHandle(info.hProcess);
        if code != 0 {
            return Err(fill("the setup step failed (code {})", &[&code]));
        }
    }
    if ready() {
        Ok(())
    } else {
        Err(tr("the service still can't be controlled").into())
    }
}

/// Starts or stops the service and waits (up to 20 s) until it gets there. Blocks; call off
/// the UI thread. Returns whether it's running afterwards.
pub fn set_running(on: bool) -> Result<bool, String> {
    let h = open(SERVICE_START | SERVICE_STOP | SERVICE_QUERY_STATUS).map_err(|_| tr("LiteTray isn't allowed to control Apollo (turn the integration off and on in Settings)").to_string())?;
    let mut st = SERVICE_STATUS::default();
    unsafe {
        let _ = QueryServiceStatus(h.0, &mut st);
        let is_on = matches!(st.dwCurrentState, SERVICE_RUNNING | SERVICE_START_PENDING);
        if on && !is_on {
            StartServiceW(h.0, None).map_err(|e| e.message().to_string())?;
        } else if !on && st.dwCurrentState == SERVICE_RUNNING {
            ControlService(h.0, SERVICE_CONTROL_STOP, &mut st).map_err(|e| e.message().to_string())?;
        }
        let want = if on { SERVICE_RUNNING } else { SERVICE_STOPPED };
        for _ in 0..80 {
            if QueryServiceStatus(h.0, &mut st).is_ok() && st.dwCurrentState == want {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(250));
        }
        Ok(st.dwCurrentState == SERVICE_RUNNING)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grant_adds_the_user_ace_once_before_the_sacl() {
        let d = "D:(A;;CCLCSWRPWPDTLOCRRC;;;SY)(A;;CCLCSWLOCRRC;;;IU)";
        assert_eq!(grant_sddl(d), format!("{d}{USER_ACE}"));
        assert_eq!(grant_sddl(&grant_sddl(d)), grant_sddl(d));
        let s = "D:(A;;CCLCSWLOCRRC;;;IU)S:(AU;FA;CCDCLCSWRPWPDTLOCRSDRCWDWO;;;WD)";
        assert_eq!(grant_sddl(s), format!("D:(A;;CCLCSWLOCRRC;;;IU){USER_ACE}S:(AU;FA;CCDCLCSWRPWPDTLOCRSDRCWDWO;;;WD)"));
    }
}
