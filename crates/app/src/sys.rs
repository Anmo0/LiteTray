//! Small Windows helpers: Keep Awake, Start with Windows (HKCU Run), single instance.

use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS, HANDLE};
use windows::Win32::System::Power::{SetThreadExecutionState, ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED};
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::CreateMutexW;

/// Keep Awake: stops sleep and the screen turning off. Call from the UI thread, which lives
/// as long as the app; it ends by itself when LiteTray exits (and so after a reboot).
pub fn keep_awake(on: bool) {
    let flags = if on { ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED } else { ES_CONTINUOUS };
    unsafe {
        SetThreadExecutionState(flags);
    }
}

const RUN_KEY: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
const RUN_VALUE: PCWSTR = w!("LiteTray");

fn exe_command() -> String {
    let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default();
    format!("\"{exe}\"")
}

/// "Start with Windows" uses a Task Scheduler task with a sign-in trigger: Windows runs it as
/// soon as you sign in, while Run-key apps are held back and started in batches (2026-12-05:
/// LiteTray came up 1 min 45 s after sign-in). The Run key stays as the fallback when the task
/// can't be created.
const TASK_NAME: &str = "LiteTray";

/// Gives Windows back what the heap holds but doesn't use: starting up takes more than staying on.
/// (Not the process's working set, whose trimming frees nothing; docs/adr/0005.)
pub fn tidy_heap() {
    use windows::Win32::System::Memory::{GetProcessHeap, HeapCompact, HeapOptimizeResources, HeapSetInformation, HEAP_FLAGS};
    // HEAP_OPTIMIZE_RESOURCES_INFORMATION: its version (1) and no flags. No heap: all of them.
    let what = [1u32, 0];
    unsafe {
        let _ = HeapSetInformation(None, HeapOptimizeResources, Some(what.as_ptr() as _), std::mem::size_of_val(&what));
        if let Ok(heap) = GetProcessHeap() {
            HeapCompact(heap, HEAP_FLAGS(0));
        }
    }
}

pub fn starts_with_windows() -> bool {
    logon_task_present() || run_key_present()
}

pub fn set_start_with_windows(on: bool) -> windows::core::Result<()> {
    if on {
        match create_logon_task() {
            Ok(()) => {
                // Only one starter: a second start would open the panel at sign-in.
                let _ = run_key_set(false);
                Ok(())
            }
            Err(e) => {
                crate::paths::log(&format!("startup task: {e}; using the Run key"));
                run_key_set(true)
            }
        }
    } else {
        let _ = delete_logon_task();
        run_key_set(false)
    }
}

/// Moves an install that starts through the Run key over to the sign-in task.
pub fn upgrade_startup() {
    if run_key_present() && !logon_task_present() && create_logon_task().is_ok() {
        let _ = run_key_set(false);
    }
}

/// The root folder of Task Scheduler, through its own COM API. (Before 1.4 this ran a hidden
/// schtasks.exe with an XML file in %TEMP%: the same pattern malware uses to persist, which
/// antivirus heuristics watch for.)
fn task_root() -> Result<windows::Win32::System::TaskScheduler::ITaskFolder, String> {
    use windows::core::BSTR;
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
    use windows::Win32::System::TaskScheduler::{ITaskService, TaskScheduler};
    use windows::Win32::System::Variant::VARIANT;
    unsafe {
        // Already initialized on the UI thread (STA); this only matters on worker threads.
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let svc: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER).map_err(|e| e.to_string())?;
        let none = VARIANT::default();
        svc.Connect(&none, &none, &none, &none).map_err(|e| e.to_string())?;
        svc.GetFolder(&BSTR::from("\\")).map_err(|e| e.to_string())
    }
}

/// The task exists and starts this exe (a moved exe doesn't count).
fn logon_task_present() -> bool {
    let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default();
    task_xml(TASK_NAME).is_some_and(|x| x.to_lowercase().contains(&xml_escape(&exe).to_lowercase()))
}

/// A task's definition, if it exists.
#[doc(hidden)]
pub fn task_xml(name: &str) -> Option<String> {
    let root = task_root().ok()?;
    unsafe { root.GetTask(&windows::core::BSTR::from(name)).and_then(|t| t.Xml()) }.ok().map(|x| x.to_string())
}

fn create_logon_task() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?.display().to_string();
    create_task(TASK_NAME, &exe)
}

/// Registers a sign-in task named `name` that starts `exe`.
#[doc(hidden)]
pub fn create_task(name: &str, exe: &str) -> Result<(), String> {
    let user = format!("{}\\{}", std::env::var("USERDOMAIN").unwrap_or_default(), std::env::var("USERNAME").unwrap_or_default());
    let xml = format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo><Description>Starts LiteTray when you sign in.</Description></RegistrationInfo>
  <Triggers><LogonTrigger><Enabled>true</Enabled><UserId>{user}</UserId></LogonTrigger></Triggers>
  <Principals><Principal id="Author"><UserId>{user}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel></Principal></Principals>
  <Settings><MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy><DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries><StopIfGoingOnBatteries>false</StopIfGoingOnBatteries><ExecutionTimeLimit>PT0S</ExecutionTimeLimit><Priority>5</Priority></Settings>
  <Actions Context="Author"><Exec><Command>{exe}</Command></Exec></Actions>
</Task>
"#,
        user = xml_escape(&user),
        exe = xml_escape(exe)
    );
    use windows::core::BSTR;
    use windows::Win32::System::TaskScheduler::{TASK_CREATE_OR_UPDATE, TASK_LOGON_INTERACTIVE_TOKEN};
    use windows::Win32::System::Variant::VARIANT;
    let root = task_root()?;
    let none = VARIANT::default();
    unsafe { root.RegisterTask(&BSTR::from(name), &BSTR::from(xml), TASK_CREATE_OR_UPDATE.0, &none, &none, TASK_LOGON_INTERACTIVE_TOKEN, &none) }.map(|_| ()).map_err(|e| e.to_string())
}

fn delete_logon_task() -> Result<(), String> {
    delete_task(TASK_NAME)
}

#[doc(hidden)]
pub fn delete_task(name: &str) -> Result<(), String> {
    let root = task_root()?;
    unsafe { root.DeleteTask(&windows::core::BSTR::from(name), 0) }.map_err(|e| e.to_string())
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Whether the HKCU Run entry exists and points at this exe.
fn run_key_present() -> bool {
    let mut buf = [0u16; 1024];
    let mut len = (buf.len() * 2) as u32;
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, RUN_KEY, RUN_VALUE, RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as _), Some(&mut len)) };
    if r.is_err() {
        return false;
    }
    let s = String::from_utf16_lossy(&buf[..(len as usize / 2).saturating_sub(1)]);
    s.eq_ignore_ascii_case(&exe_command())
}

fn run_key_set(on: bool) -> windows::core::Result<()> {
    unsafe {
        let mut key = HKEY::default();
        RegCreateKeyExW(HKEY_CURRENT_USER, RUN_KEY, None, None, REG_OPTION_NON_VOLATILE, KEY_SET_VALUE, None, &mut key, None).ok()?;
        let r = if on {
            let cmd: Vec<u16> = exe_command().encode_utf16().chain(Some(0)).collect();
            let bytes = std::slice::from_raw_parts(cmd.as_ptr() as *const u8, cmd.len() * 2);
            RegSetValueExW(key, RUN_VALUE, None, REG_SZ, Some(bytes))
        } else {
            let r = RegDeleteValueW(key, RUN_VALUE);
            if r == windows::Win32::Foundation::ERROR_FILE_NOT_FOUND { windows::Win32::Foundation::ERROR_SUCCESS } else { r }
        };
        let _ = RegCloseKey(key);
        r.ok()
    }
}
/// Holds the single-instance mutex; None means another LiteTray is already running.
pub fn single_instance() -> Option<HANDLE> {
    unsafe {
        let h = CreateMutexW(None, true, &HSTRING::from(r"Local\LiteTray-6f1c2a7e-0b5d-4e1a-9a43-2d7e8c51f0b9")).ok()?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            None
        } else {
            Some(h)
        }
    }
}

/// Starts Voicemeeter minimised in the background if it isn't running (the Voicemeeter Sound
/// Setup needs it). Picks the edition whose settings file the owner has (Potato, Banana, or the
/// standard one) and the folder from its uninstall entry. Runs on its own thread.
pub fn ensure_voicemeeter() {
    std::thread::spawn(|| {
        if voicemeeter_running() {
            return;
        }
        let dir = voicemeeter_dir();
        let appdata = std::env::var("APPDATA").unwrap_or_default();
        let has = |f: &str| std::path::Path::new(&appdata).join(f).exists();
        let exe = if has("VoiceMeeterPotatoDefault.xml") {
            "voicemeeter8x64.exe"
        } else if has("VoiceMeeterBananaDefault.xml") {
            "voicemeeterpro_x64.exe"
        } else {
            "voicemeeter_x64.exe"
        };
        let path = std::path::Path::new(&dir).join(exe);
        if !path.exists() {
            crate::paths::log(&format!("voicemeeter: {} not found", path.display()));
            return;
        }
        crate::paths::log(&format!("voicemeeter: starting {}", path.display()));
        use windows::Win32::UI::WindowsAndMessaging::*;
        unsafe {
            let before = GetForegroundWindow();
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED);
            windows::Win32::UI::Shell::ShellExecuteW(None, w!("open"), &HSTRING::from(path.as_os_str()), PCWSTR::null(), &HSTRING::from(dir.as_str()), SW_SHOWMINNOACTIVE);
            // Voicemeeter ignores the minimised start and shows its mixer in front, sometimes
            // with its "About" window on top. For 10 s: close the About window when it shows up
            // (owner, 2026-11-30), minimise the mixer once (its own tray option then hides it),
            // and hand focus back to whatever the owner was using.
            let mut minimised = false;
            for _ in 0..100 {
                std::thread::sleep(std::time::Duration::from_millis(100));
                let mut acted = false;
                if let Some(a) = voicemeeter_window(true) {
                    let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(Some(a), WM_CLOSE, windows::Win32::Foundation::WPARAM(0), windows::Win32::Foundation::LPARAM(0));
                    crate::paths::log("voicemeeter: closed its About window");
                    acted = true;
                }
                if !minimised {
                    if let Some(h) = voicemeeter_window(false) {
                        std::thread::sleep(std::time::Duration::from_millis(300));
                        let _ = ShowWindow(h, SW_SHOWMINNOACTIVE);
                        minimised = true;
                        acted = true;
                    }
                }
                if acted && !before.is_invalid() {
                    let _ = SetForegroundWindow(before);
                }
            }
        }
    });
}

/// A visible Voicemeeter window: its mixer, or (`about`) its "About" licence dialog.
fn voicemeeter_window(about: bool) -> Option<windows::Win32::Foundation::HWND> {
    use windows::core::BOOL;
    use windows::Win32::Foundation::{HWND, LPARAM};
    use windows::Win32::UI::WindowsAndMessaging::*;
    let pids = voicemeeter_pids();
    if pids.is_empty() {
        return None;
    }
    struct Find {
        pids: Vec<u32>,
        about: bool,
        hit: Option<HWND>,
    }
    unsafe extern "system" fn each(h: HWND, lp: LPARAM) -> BOOL {
        let f = &mut *(lp.0 as *mut Find);
        let mut pid = 0u32;
        GetWindowThreadProcessId(h, Some(&mut pid));
        let mut cls = [0u16; 64];
        let n = GetClassNameW(h, &mut cls) as usize;
        let cls = String::from_utf16_lossy(&cls[..n]);
        let mut title = [0u16; 64];
        let tn = GetWindowTextW(h, &mut title) as usize;
        let title = String::from_utf16_lossy(&title[..tn]);
        let wanted = if f.about { cls == "#32770" && title.starts_with("About") } else { cls.contains("Voicemeeter0MainWindow") };
        if f.pids.contains(&pid) && IsWindowVisible(h).as_bool() && wanted {
            f.hit = Some(h);
            return false.into();
        }
        true.into()
    }
    let mut f = Find { pids, about, hit: None };
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&mut f as *mut Find as isize));
    }
    f.hit
}

fn voicemeeter_running() -> bool {
    !voicemeeter_pids().is_empty()
}

/// Process ids of any running Voicemeeter edition.
fn voicemeeter_pids() -> Vec<u32> {
    use windows::Win32::System::Diagnostics::ToolHelp::*;
    let mut out = Vec::new();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return out };
        let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut ok = Process32FirstW(snap, &mut e).is_ok();
        while ok {
            let n = String::from_utf16_lossy(&e.szExeFile[..e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len())]).to_lowercase();
            if ["voicemeeter.exe", "voicemeeter_x64.exe", "voicemeeterpro.exe", "voicemeeterpro_x64.exe", "voicemeeter8.exe", "voicemeeter8x64.exe"].contains(&n.as_str()) {
                out.push(e.th32ProcessID);
            }
            ok = Process32NextW(snap, &mut e).is_ok();
        }
        let _ = windows::Win32::Foundation::CloseHandle(snap);
    }
    out
}

/// Voicemeeter's folder, from its uninstall entry (the setup exe sits in the install folder).
fn voicemeeter_dir() -> String {
    let fallback = r"C:\Program Files (x86)\VB\Voicemeeter".to_string();
    let mut buf = [0u16; 520];
    let mut len = (buf.len() * 2) as u32;
    let ok = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            w!(r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\VB:Voicemeeter {17359A74-1236-5467}"),
            w!("UninstallString"),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr() as _),
            Some(&mut len),
        )
    }
    .is_ok();
    if !ok {
        return fallback;
    }
    let s = String::from_utf16_lossy(&buf[..buf.iter().position(|&c| c == 0).unwrap_or(0)]);
    std::path::Path::new(s.trim_matches('"')).parent().map(|p| p.display().to_string()).unwrap_or(fallback)
}
/// Restarts Explorer (the taskbar and desktop), e.g. to clear TranslucentTB's stuck helper.
/// Only on the owner's click from the tray menu.
pub fn restart_explorer() {
    // Through Restart Manager, the API installers use to close and reopen Explorer: Explorer
    // shuts down cleanly and Windows starts it again (no hidden taskkill).
    std::thread::spawn(|| unsafe {
        use windows::Win32::System::RestartManager::*;
        let mut session = 0u32;
        let mut key = [0u16; CCH_RM_SESSION_KEY as usize + 1];
        if RmStartSession(&mut session, None, windows::core::PWSTR(key.as_mut_ptr())).is_err() {
            return;
        }
        let windir = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".into());
        let exe = windows::core::HSTRING::from(format!(r"{windir}\explorer.exe"));
        if RmRegisterResources(session, Some(&[windows::core::PCWSTR(exe.as_ptr())]), None, None).is_ok() && RmShutdown(session, RmForceShutdown.0 as u32, None).is_ok() {
            let _ = RmRestart(session, None, None);
        }
        let _ = RmEndSession(session);
    });
}
/// A string value from the registry, if present.
fn reg_string(root: HKEY, subkey: &str, value: &str) -> Option<String> {
    let mut buf = [0u16; 1024];
    let mut len = (buf.len() * 2) as u32;
    unsafe {
        RegGetValueW(root, &windows::core::HSTRING::from(subkey), &windows::core::HSTRING::from(value), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as _), Some(&mut len)).ok().ok()?;
    }
    Some(String::from_utf16_lossy(&buf[..buf.iter().position(|&c| c == 0).unwrap_or(0)]))
}

/// The optional integrations LiteTray can work with, and whether each is installed here.
pub mod installed {
    use super::*;
    use std::path::Path;

    fn env_path(var: &str, rest: &str) -> bool {
        std::env::var(var).map(|v| Path::new(&v).join(rest).exists()).unwrap_or(false)
    }

    /// SteelSeries GG with Sonar (GG writes coreProps.json for its local API).
    pub fn sonar() -> bool {
        env_path("ProgramData", r"SteelSeries\GG\coreProps.json")
    }

    pub fn voicemeeter() -> bool {
        reg_string(HKEY_LOCAL_MACHINE, r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\VB:Voicemeeter {17359A74-1236-5467}", "UninstallString").is_some()
    }

    pub fn obs() -> bool {
        env_path("ProgramFiles", r"obs-studio\bin\64bit\obs64.exe") || env_path("APPDATA", r"obs-studio\plugin_config\obs-websocket")
    }

    /// TranslucentTB from the Microsoft Store.
    pub fn translucenttb() -> bool {
        crate::keeper::ttb_installed()
    }

    /// Wallpaper Engine from Steam (app 431960).
    pub fn wallpaper_engine() -> bool {
        [r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\Steam App 431960", r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\Steam App 431960"]
            .iter()
            .any(|k| reg_string(HKEY_LOCAL_MACHINE, k, "InstallLocation").is_some())
    }
}

/// True when an Arabic keyboard layout is installed (the layout fix is for Arabic/English).
pub fn has_arabic_layout() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyboardLayoutList, HKL};
    unsafe {
        let mut list = [HKL::default(); 32];
        let n = GetKeyboardLayoutList(Some(&mut list)) as usize;
        list[..n.min(32)].iter().any(|h| (h.0 as usize & 0x3FF) == 0x01)
    }
}

/// Windows itself is shown in Arabic.
pub fn windows_in_arabic() -> bool {
    unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() & 0x3FF == 0x01 }
}

/// The Hijri date (year, month, day) of a Gregorian date by Windows' Umm al-Qura calendar,
/// the default calendar of the ar-SA locale. This is the app's only Hijri source.
pub fn umm_al_qura(y: i32, m: u32, d: u32) -> Option<(i32, u32, u32)> {
    use windows::Win32::Foundation::SYSTEMTIME;
    use windows::Win32::Globalization::{GetDateFormatEx, GetLocaleInfoEx, ENUM_DATE_FORMATS_FLAGS, LOCALE_ICALENDARTYPE};
    // Only the Umm al-Qura calendar (CAL_UMALQURA = 23), never another Hijri reckoning.
    let mut cal = [0u16; 8];
    let n = unsafe { GetLocaleInfoEx(w!("ar-SA"), LOCALE_ICALENDARTYPE, Some(&mut cal)) };
    if n <= 1 || String::from_utf16_lossy(&cal[..n as usize - 1]).trim() != "23" {
        return None;
    }
    let st = SYSTEMTIME { wYear: y as u16, wMonth: m as u16, wDay: d as u16, ..Default::default() };
    let mut buf = [0u16; 64];
    let n = unsafe { GetDateFormatEx(w!("ar-SA"), ENUM_DATE_FORMATS_FLAGS(0), Some(&st), w!("d/M/yyyy"), Some(&mut buf), PCWSTR::null()) };
    if n <= 1 {
        return None;
    }
    // Arabic-Indic digits, in case the locale uses them, become ASCII.
    let s: String = String::from_utf16_lossy(&buf[..n as usize - 1])
        .chars()
        .filter_map(|c| match c {
            '\u{0660}'..='\u{0669}' => char::from_digit(c as u32 - 0x0660, 10),
            '0'..='9' | '/' => Some(c),
            _ => None,
        })
        .collect();
    let mut it = s.split('/').map(|p| p.parse::<u32>().ok());
    let (hd, hm, hy) = (it.next()??, it.next()??, it.next()??);
    (hy > 1300 && (1..=12).contains(&hm)).then_some((hy as i32, hm, hd))
}

/// An elegant Arabic face for the prayer card: Amiri where installed, else Sakkal Majalla,
/// which ships with Windows. Looked up once.
pub fn arabic_face() -> &'static str {
    static FACE: std::sync::OnceLock<&'static str> = std::sync::OnceLock::new();
    FACE.get_or_init(|| if font_installed("Amiri") { "Amiri" } else { "Sakkal Majalla" })
}

/// GDI substitutes another face for one that's missing: ask for it and compare the name.
fn font_installed(name: &str) -> bool {
    use windows::Win32::Graphics::Gdi::*;
    unsafe {
        let dc = CreateCompatibleDC(None);
        let font = CreateFontW(-16, 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, DEFAULT_QUALITY, 0, &HSTRING::from(name));
        let old = SelectObject(dc, font.into());
        let mut buf = [0u16; 64];
        let n = GetTextFaceW(dc, Some(&mut buf));
        SelectObject(dc, old);
        let _ = DeleteObject(font.into());
        let _ = DeleteDC(dc);
        n > 1 && String::from_utf16_lossy(&buf[..n as usize - 1]).eq_ignore_ascii_case(name)
    }
}

/// Windows' app theme is light (Settings > Personalization > Colors).
pub fn light_apps() -> bool {
    let (mut v, mut n) = (1u32, 4u32);
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"), w!("AppsUseLightTheme"), RRF_RT_REG_DWORD, None, Some(&mut v as *mut u32 as _), Some(&mut n)) };
    r.is_err() || v == 1
}

/// "Transparency effects" are on in Windows (Settings > Personalization > Colors).
pub fn transparency() -> bool {
    let (mut v, mut n) = (1u32, 4u32);
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"), w!("EnableTransparency"), RRF_RT_REG_DWORD, None, Some(&mut v as *mut u32 as _), Some(&mut n)) };
    r.is_err() || v == 1
}

/// The PC's current offset from UTC in hours, daylight saving included.
pub fn utc_offset_hours() -> f64 {
    use windows::Win32::System::Time::{GetTimeZoneInformation, TIME_ZONE_INFORMATION};
    let mut tz = TIME_ZONE_INFORMATION::default();
    // 2 = TIME_ZONE_ID_DAYLIGHT; 0 and 1 use the standard bias.
    let id = unsafe { GetTimeZoneInformation(&mut tz) };
    let bias = tz.Bias + if id == 2 { tz.DaylightBias } else { tz.StandardBias };
    -(bias as f64) / 60.0
}

/// Windows' own reminder sound, from the user's sound scheme (silent if they have none there).
/// Twice: it is one soft second, easily lost under music or a talk.
pub fn reminder_sound() {
    use windows::Win32::Media::Audio::{PlaySoundW, SND_ALIAS, SND_NODEFAULT};
    std::thread::spawn(|| {
        for _ in 0..2 {
            if !unsafe { PlaySoundW(w!("Notification.Reminder"), None, SND_ALIAS | SND_NODEFAULT) }.as_bool() {
                crate::paths::log("reminder sound: Windows couldn't play it");
            }
        }
    });
}
