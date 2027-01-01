//! The user's own buttons, as far as Windows is concerned: opening what one stands for, the
//! dialogs and the list of programs to pick one from, and a website's icon.
//!
//! Everything here can take a while (a sleeping disk, a folder on the network, a question from
//! Windows), so none of it belongs on the UI thread: `thread` gives it one of its own.

use litetray_core::buttons::{self, Button, Kind, START_MENU};
use litetray_core::lang::{fill, tr};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use windows::core::{w, Interface, BSTR, HSTRING, PCWSTR};
use windows::Win32::Foundation::{ERROR_CANCELLED, HWND};
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::*;

static BUSY: AtomicUsize = AtomicUsize::new(0);

/// Something of the above is going on: the process has to stay for it.
pub fn busy() -> bool {
    BUSY.load(SeqCst) > 0
}

/// Runs `f` on a thread of its own, as the shell wants it (a COM apartment).
pub fn thread(f: impl FnOnce() + Send + 'static) {
    BUSY.fetch_add(1, SeqCst);
    let run = move || {
        unsafe {
            let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
            f();
            if com.is_ok() {
                CoUninitialize();
            }
        }
        BUSY.fetch_sub(1, SeqCst);
    };
    if std::thread::Builder::new().name("opener".into()).spawn(run).is_err() {
        BUSY.fetch_sub(1, SeqCst);
    }
}

/// Opens what a button stands for, as a double click on it would. The target goes to Windows as it
/// is, never as part of a command line. Err: what to tell the user.
pub fn open(b: &Button) -> Result<(), String> {
    let gone = || fill("{} isn't there any more.", &[&b.name]);
    if !b.is_sound() {
        return Err(gone());
    }
    let path = Path::new(&b.target);
    let there = match b.kind {
        Kind::Site => true,
        Kind::Folder => path.is_dir(),
        Kind::Program if b.target.starts_with(START_MENU) => is_item(&b.target),
        Kind::Program => path.exists(),
    };
    if !there {
        return Err(gone());
    }
    // A program finds its own files, as it does when it is opened in its folder.
    let dir = if b.kind == Kind::Program { path.parent().filter(|p| p.is_dir()).map(Path::to_path_buf) } else { None };
    // LiteTray run as administrator doesn't hand that on: Explorer opens it then, with the user's
    // usual rights.
    let done = if is_elevated() { through_explorer(&b.target, dir.as_deref()) } else { directly(&b.target, dir.as_deref()) };
    match done {
        Err(e) if e.code() == ERROR_CANCELLED.to_hresult() => Ok(()),
        Err(e) => {
            crate::paths::log(&format!("open {}: {e}", b.target));
            Err(fill("Windows couldn't open {}.", &[&b.name]))
        }
        Ok(()) => Ok(()),
    }
}

fn directly(target: &str, dir: Option<&Path>) -> windows::core::Result<()> {
    let (target, dir) = (HSTRING::from(target), dir.map(|d| HSTRING::from(d.as_os_str())));
    let mut i = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
        lpFile: PCWSTR(target.as_ptr()),
        lpDirectory: dir.as_ref().map_or(PCWSTR::null(), |d| PCWSTR(d.as_ptr())),
        nShow: windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL.0,
        ..Default::default()
    };
    unsafe { ShellExecuteExW(&mut i) }
}

/// Asks the Explorer that shows the desktop to open it.
fn through_explorer(target: &str, dir: Option<&Path>) -> windows::core::Result<()> {
    use windows::Win32::System::Variant::VARIANT;
    use windows::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, ASFW_ANY, SW_SHOWNORMAL};
    unsafe {
        let all: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_LOCAL_SERVER)?;
        let (desktop, none) = (VARIANT::from(0i32), VARIANT::default());
        let mut h = 0;
        let found = all.FindWindowSW(&desktop, &none, SWC_DESKTOP, &mut h, SWFO_NEEDDISPATCH)?;
        let browser: IShellBrowser = found.cast::<IServiceProvider>()?.QueryService(&SID_STopLevelBrowser)?;
        let background: IDispatch = browser.QueryActiveShellView()?.GetItemObject(SVGIO_BACKGROUND)?;
        let shell: IShellDispatch2 = background.cast::<IShellFolderViewDual>()?.Application()?.cast()?;
        let _ = AllowSetForegroundWindow(ASFW_ANY);
        let dir = dir.map_or_else(VARIANT::default, |d| VARIANT::from(BSTR::from(d.to_string_lossy().as_ref())));
        shell.ShellExecute(&BSTR::from(target), &none, &dir, &none, &VARIANT::from(SW_SHOWNORMAL.0))
    }
}

/// This process has an administrator's rights.
fn is_elevated() -> bool {
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() {
            return false;
        }
        let (mut e, mut n) = (TOKEN_ELEVATION::default(), 0);
        let ok = GetTokenInformation(token, TokenElevation, Some(&mut e as *mut _ as _), std::mem::size_of::<TOKEN_ELEVATION>() as u32, &mut n).is_ok();
        let _ = CloseHandle(token);
        ok && e.TokenIsElevated != 0
    }
}

fn is_item(name: &str) -> bool {
    unsafe { SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(name), None) }.is_ok()
}

/// Windows' own dialog for a program or a shortcut to one, or for a folder. Returns when it closes;
/// `owner` takes no clicks until then. None: nothing was picked.
pub fn ask(owner: isize, folder: bool) -> Option<PathBuf> {
    use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
    unsafe {
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        // A shortcut is taken itself, not what it points to: it has the icon and the arguments.
        let how = FOS_FORCEFILESYSTEM | FOS_NODEREFERENCELINKS | FOS_DONTADDTORECENT | FOS_NOCHANGEDIR | if folder { FOS_PICKFOLDERS } else { FOS_FILEMUSTEXIST };
        d.SetOptions(d.GetOptions().ok()? | how).ok()?;
        let _ = d.SetTitle(&HSTRING::from(if folder { tr("Pick a folder") } else { tr("Pick a program or a shortcut") }));
        let what = HSTRING::from(tr("Programs and shortcuts"));
        if !folder {
            let _ = d.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: PCWSTR(what.as_ptr()), pszSpec: w!("*.exe;*.lnk;*.url;*.appref-ms;*.bat;*.cmd") }]);
            if let Ok(desktop) = SHGetKnownFolderItem::<IShellItem>(&FOLDERID_Desktop, KF_FLAG_DEFAULT, None) {
                let _ = d.SetDefaultFolder(&desktop);
            }
        }
        d.Show(Some(HWND(owner as _))).ok()?;
        let name = d.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let path = name.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(name.0 as _));
        path
    }
}

/// The programs in the Start menu, desktop and Store ones alike: name and target, sorted.
pub fn programs() -> Vec<(String, String)> {
    let mut all = Vec::new();
    unsafe {
        let Ok(folder) = SHCreateItemFromParsingName::<_, _, IShellItem>(w!("shell:AppsFolder"), None) else { return all };
        let Ok(items) = folder.BindToHandler::<_, IEnumShellItems>(None, &BHID_EnumItems) else { return all };
        let text = |i: &IShellItem, how| {
            let p = i.GetDisplayName(how).ok()?;
            let s = p.to_string().ok();
            CoTaskMemFree(Some(p.0 as _));
            s
        };
        loop {
            let mut one = [None];
            if items.Next(&mut one, None).is_err() {
                break;
            }
            let [Some(i)] = one else { break };
            if let (Some(name), Some(id)) = (text(&i, SIGDN_NORMALDISPLAY), text(&i, SIGDN_PARENTRELATIVEPARSING)) {
                // Help pages and websites that programs put there.
                if !id.contains("://") && !name.trim().is_empty() {
                    all.push((name, format!("{START_MENU}{id}")));
                }
            }
        }
    }
    all.sort_by_cached_key(|p| p.0.to_lowercase());
    all
}

/// Where a website's icon is kept.
pub fn icon_file(b: &Button) -> PathBuf {
    crate::paths::dir().join("icons").join(format!("{:08x}.img", b.id()))
}

/// Asks a website for its icon and keeps it. Nobody else is asked: no icon service gets to know
/// which sites someone has buttons for.
pub fn fetch_icon(b: &Button) -> bool {
    const WAIT: i32 = 6000;
    let get = |url: &str, what: &str| crate::apart::get(url, what, WAIT).ok().filter(|d| d.len() < 2 << 20);
    let Some(root) = buttons::site_root(&b.target).filter(|r| r.starts_with("https://")) else { return false };
    let named = || {
        let page = get(&b.target, "text/html")?;
        get(&buttons::resolve(&b.target, &buttons::icon_in(&String::from_utf8_lossy(&page))?)?, "image/*")
    };
    let good = |d: &Vec<u8>| crate::appicon::picture(d, 32).is_some();
    let Some(data) = named().filter(good).or_else(|| get(&format!("{root}/favicon.ico"), "image/*").filter(good)) else { return false };
    let file = icon_file(b);
    let _ = file.parent().map(std::fs::create_dir_all);
    std::fs::write(file, data).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_programs_and_opens_nothing_that_is_gone() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        }
        let all = programs();
        assert!(all.len() > 3, "{all:?}");
        assert!(all.iter().all(|p| is_item(&p.1)), "{all:?}");
        let b = |kind, t: &str| Button { kind, name: "X".into(), target: t.into(), hidden: false };
        for gone in [b(Kind::Program, r"C:\not\there.exe"), b(Kind::Folder, r"C:\not there"), b(Kind::Program, r"shell:AppsFolder\not.there!App"), b(Kind::Site, "file:///C:/Windows")] {
            assert_eq!(open(&gone), Err("X isn't there any more.".into()), "{gone:?}");
        }
    }
}
