# LiteTray: features and risks research

*Research date: 2026-11-29. Target machine: Windows 11 Pro 10.0.26300 (Insider-era build), Ryzen 7 9700X (iGPU) + RTX 5070 Ti, BenQ ZOWIE XL + ASUS VG27AQ3A (2560x1440@180 Hz), wireless headset.*

**How to read the citations.** Every claim has a link. **[P]** marks a primary source: Microsoft Learn, a project's own repository, source code or issue tracker, or a spec. **[S]** marks a secondary-only claim. **[L]** marks a local, read-only inspection of the PC Manager 3.23.3.0 binaries on this machine. For [L] I extracted strings from `C:\Program Files\WindowsApps\Microsoft.MicrosoftPCManager_3.23.3.0_x64__8wekyb3d8bbwe\PCManager\*.dll`. I did not decompile anything, and nothing was changed.

---

## 1. Feature inventory of the apps being replaced

### 1.1 EarTrumpet (C#/WPF, about 88 MB on this machine)

| Feature people use | Mechanism / API | Source |
|---|---|---|
| Per-app volume and mute, multi-channel peak meters | Core Audio sessions: `IAudioSessionManager2` → `IAudioSessionEnumerator` → `IAudioSessionControl2`, `ISimpleAudioVolume`, `IAudioMeterInformation`; endpoints through `IMMDeviceEnumerator`, `IAudioEndpointVolume`, `IMMNotificationClient` | [P] interop folder: https://github.com/File-New-Project/EarTrumpet/tree/master/EarTrumpet/Interop/MMDeviceAPI |
| **Move an app to a different output device** | Undocumented WinRT factory `Windows.Media.Internal.AudioPolicyConfig`, obtained with `RoGetActivationFactory`, then `SetPersistedDefaultAudioEndpoint(pid, flow, role, HSTRING deviceId)`. The device ID must be wrapped as `\\?\SWD#MMDEVAPI#{id}#{e6327cad-dcec-4949-ae8a-991e976a79d2}` (render) or `…#{2eef81be-33fa-4800-9670-1cd474972c3f}` (capture). It is set for both `eMultimedia` and `eConsole`. | [P] https://github.com/File-New-Project/EarTrumpet/blob/master/EarTrumpet/DataModel/WindowsAudio/Internal/AudioPolicyConfigService.cs, https://github.com/File-New-Project/EarTrumpet/blob/master/EarTrumpet/Interop/Helpers/AudioPolicyConfigFactoryImplFor21H2.cs |
| Set the default playback device | Undocumented COM `IPolicyConfig` (IID `F8679F50-850A-41CF-9C72-430F290290C8`), `SetDefaultEndpoint(id, role)`. The source notes that the IID was different on Windows 10 TH1 and TH2. | [P] https://github.com/File-New-Project/EarTrumpet/blob/master/EarTrumpet/Interop/MMDeviceAPI/IPolicyConfig.cs |
| Hotkeys | `RegisterHotKey`-style hotkey manager | [P] https://github.com/File-New-Project/EarTrumpet/blob/master/EarTrumpet/Interop/Helpers/HotkeyManager.cs |
| Tray icon, scroll-wheel volume on the icon | `Shell_NotifyIconW` (NIM_ADD/MODIFY/SETVERSION). It re-adds the icon on `WM_TASKBARCREATED` and on `WM_SETTINGCHANGE/SPI_SETWORKAREA`. Wheel input comes from Raw Input (`WM_INPUT`) when the cursor is inside `Shell_NotifyIconGetRect`. | [P] https://github.com/File-New-Project/EarTrumpet/blob/master/EarTrumpet/UI/Helpers/ShellNotifyIcon.cs |
| Single instance | Named mutex `Local\EarTrumpet-<guid>` | [P] https://github.com/File-New-Project/EarTrumpet/blob/master/EarTrumpet/Interop/Helpers/SingleInstanceAppMutex.cs |

### 1.2 TranslucentTB (C++/WinRT, about 82 MB on this machine)

| Feature | Mechanism | Source |
|---|---|---|
| Taskbar states: Normal, Opaque, Clear, Blur, Acrylic, each with a custom colour. Blur works only on Windows 10 and Windows 11 build 22000. | **Windows 10 path:** `ExplorerHooks.dll` is injected into explorer.exe with `SetWindowsHookEx(WH_CALLWNDPROC, …, tid_of_taskbar_thread)`. Inside Explorer it uses **Detours** to hook the undocumented `user32!SetWindowCompositionAttribute`. When Explorer sets `WCA_ACCENT_POLICY`, the hook asks the TTB worker window for the desired accent through `SendMessageTimeout(…, SMTO_ABORTIFHUNG, 100 ms)`. | [P] https://github.com/TranslucentTB/TranslucentTB/blob/release/ExplorerHooks/api.cpp, https://github.com/TranslucentTB/TranslucentTB/blob/release/ExplorerHooks/swcadetour.cpp, README https://github.com/TranslucentTB/TranslucentTB |
| Same states on the Windows 11 XAML taskbar | **Windows 11 path:** `ExplorerTAP.dll` is injected the same way (a WH_CALLWNDPROC hook plus a Detours payload marker). It then calls `InitializeXamlDiagnosticsEx`, which pins the DLL in Explorer for good, to attach a XAML diagnostics "TAP". A `VisualTreeWatcher` looks for the `Taskbar.TaskbarFrame` element and its background fill/stroke rectangles and swaps their brushes. Explorer exposes this as a COM `TaskbarAppearanceService` registered with `RegisterActiveObject`. | [P] https://github.com/TranslucentTB/TranslucentTB/blob/release/ExplorerTAP/api.cpp, https://github.com/TranslucentTB/TranslucentTB/blob/release/ExplorerTAP/tapsite.cpp, https://github.com/TranslucentTB/TranslucentTB/blob/release/ExplorerTAP/taskbarappearanceservice.cpp |
| Dynamic modes: different state when a window is maximised, a window is visible, or Start, Search or Task View is open | Window and visibility monitoring (`taskviewvisibilitymonitor`, multitasking view sink) | [P] https://github.com/TranslucentTB/TranslucentTB/tree/release/ExplorerHooks, README |
| Hide the taskbar line (Windows 11) | `SetTaskbarBorderVisibility` in the TAP service | [P] taskbarappearanceservice.cpp (link above) |

**Bottom line: yes, TranslucentTB injects DLLs into explorer.exe and patches the live XAML visual tree.** It does not just call an undocumented API from its own process.

### 1.3 Twinkle Tray (Electron + Node native modules, about 444 MB on this machine)

| Feature | Mechanism | Source |
|---|---|---|
| Brightness slider per external monitor | DDC/CI through dxva2: `EnumDisplayMonitors` → `GetPhysicalMonitorsFromHMONITOR` → `GetVCPFeatureAndVCPFeatureReply` / `SetVCPFeature`, with VCP 0x10 by default. It also uses the high-level `GetMonitorBrightness`. | [P] https://github.com/xanderfrangos/twinkle-tray/blob/master/src/modules/node-ddcci/ddcci.cc |
| Brightness on internal or laptop panels | WMI `root\WMI`: read `WmiMonitorBrightness`, set with `WmiMonitorBrightnessMethods.WmiSetBrightness` | [P] https://github.com/xanderfrangos/twinkle-tray/blob/master/src/modules/wmi-bridge/wmi-bridge.cc |
| Contrast, volume, power, input source ("DDC/CI controls") | Arbitrary VCP read/write. The capabilities string comes from `GetCapabilitiesStringLength` plus `CapabilitiesRequestAndCapabilitiesReply`. | [P] ddcci.cc, https://github.com/xanderfrangos/twinkle-tray/blob/master/src/Monitors.js |
| Per-model brightness VCP override (some monitors use 0x13 or 0x6B instead of 0x10) | `userDDCBrightnessVCPs` map in Monitors.js | [P] Monitors.js, https://github.com/xanderfrangos/twinkle-tray/issues/1301 |
| Time-of-day and idle schedules, hotkeys, linked levels, normalisation | App logic | [P] README https://github.com/xanderfrangos/twinkle-tray |
| Matching DDC handles to displays | `EnumDisplayDevices` plus `QueryDisplayConfig`/`DisplayConfigGetDeviceInfo`. Changed in 2026 after handles were sent to the wrong monitor. | [P] https://github.com/xanderfrangos/twinkle-tray/pull/1286 |
| Software fallback | `SetDeviceGammaRamp` for displays with no DDC and no WMI, skipped when HDR is on (added 2026) | [P] https://github.com/xanderfrangos/twinkle-tray/pull/1307 |

### 1.4 Microsoft PC Manager 3.23.3.0 (.NET 8, WPF + WebView2; about 440 MB across 3 processes)

Processes on this machine: `MSPCManager.exe` (UI), `MSPCManagerCore.exe` (its image path cannot be read from a non-elevated shell, so it is probably elevated), and `PCManager Service Store` (a Windows service, start type Automatic) [L].

| Feature (advertised [P] https://pcmanager.microsoft.com/en-us, or seen in the binaries [L]) | What it does / mechanism |
|---|---|
| **Boost (memory)** | See §2 |
| Boost: background apps ("BoostSoftware", process list, startup plugin) | Lists heavy processes and offers to end them. Rule lists target 3rd-party startup items such as Discord, Razer, LogiLDA, WeChat and Creative [L, PCBoost.dll embedded JSON] |
| Startup app management | `StartupPlugin`, `SetStartupStateAsync`, `PCBSchTaskSet` (scheduled tasks), `PCBSvcSet` (services) [L] |
| Deep cleanup / temp files | `Plugin.CleanTrash.*` [L]. The site also says it can call Windows Storage Sense [P] |
| Storage management, large files | Advertised [P] |
| Pop-up management | `ADBlock` contract [L], "Pop-up management" [P] |
| Health check, threat scan | Advertised [P] (uses Defender) |
| Default-browser protection, network repair (`SetDNSServerSearchOrder`), uninstall helper, "AntiHack" | Strings in MSPCManager.dll / MSPCManagerCore.dll [L] |

---

## 2. PC Manager "Memory boost": what it really does

### 2.1 Mechanism: strong evidence from the binaries [L]

- `MSPCManagerCore.dll` (the elevated core) contains a memory-clean routine driven by a bitmask (`MemoryCleanMask`, `PCBMemClean`). Its log strings are:
  `ReductWorkingSets`, `ReductStandbyList`, `ReductLowPriorityStandbyList`, `ReductModifiedList`, `ReductCombineMemoryLists`, `ReductFileCache`.
  It also has the symbols `SetSystemInformation`, `SystemInformationClass`, `SystemFileCacheInformation`, `MemoryCombineInformationEX` and `SetProcessPrivilege`.
- `Microsoft.WIC.PCManager.Plugin.PCBoost.dll` (the UI plugin) contains `SetProcessWorkingSetSizeWrap`, `NtQuerySystemInformationWrap`, `GetWorkingSetPrivateData`, `MemoryBoostMask` (default config value `0`), `_lastAvailableMemory`, `StartPercentage`, `EndPercentage` and `PercentageReduce`. These fit "Smart Boost": trigger above an X% memory threshold.
- These names map one-to-one onto the well-known undocumented `NtSetSystemInformation` memory commands that Mem Reduct, RAMMap and ISLC use. Mem Reduct's own source uses the same "Reduct" naming:

| PC Manager string [L] | Equivalent call (as in Mem Reduct source [P]) | Privilege needed |
|---|---|---|
| ReductWorkingSets | `NtSetSystemInformation(SystemMemoryListInformation, MemoryEmptyWorkingSets)`: trims **every** process. PCBoost also calls `SetProcessWorkingSetSize(h, -1, -1)` per process. | SeProfileSingleProcessPrivilege (system-wide); PROCESS_SET_QUOTA (per process) |
| ReductStandbyList | `… MemoryPurgeStandbyList` | SeProfileSingleProcessPrivilege |
| ReductLowPriorityStandbyList | `… MemoryPurgeLowPriorityStandbyList` | SeProfileSingleProcessPrivilege |
| ReductModifiedList | `… MemoryFlushModifiedList` (writes dirty pages out to disk) | SeProfileSingleProcessPrivilege |
| ReductFileCache | `NtSetSystemInformation(SystemFileCacheInformationEx, …)` (shrinks the system file cache working set) | SeIncreaseQuotaPrivilege |
| ReductCombineMemoryLists | `NtSetSystemInformation(SystemCombinePhysicalMemoryInformation, MEMORY_COMBINE_INFORMATION_EX)` (dedupes identical pages, Windows 10+) | (admin) |

Sources:
- Mem Reduct implementation: [P] https://github.com/henrypp/memreduct/blob/master/src/main.c (lines about 388–470). It enables `SE_PROF_SINGLE_PROCESS_PRIVILEGE` and `SE_INCREASE_QUOTA_PRIVILEGE`, and refuses to run unless elevated.
- Enum and privilege annotations: [P] phnt (System Informer headers) https://github.com/winsiderss/phnt/blob/master/ntexapi.h. Its comments read "SystemMemoryListInformation … (requires SeProfileSingleProcessPrivilege)" and "SystemFileCacheInformationEx … (requires SeIncreaseQuotaPrivilege)".
- Per-process trim: [P] https://learn.microsoft.com/en-us/windows/win32/api/memoryapi/nf-memoryapi-setprocessworkingsetsize ("(SIZE_T)–1 … removes as many pages as possible"; needs PROCESS_SET_QUOTA). Also [P] https://learn.microsoft.com/en-us/windows/win32/api/psapi/nf-psapi-emptyworkingset
- System file cache: [P] https://learn.microsoft.com/en-us/windows/win32/api/memoryapi/nf-memoryapi-setsystemfilecachesize (needs SE_INCREASE_QUOTA_NAME)
- RAMMap exposes the same "Empty …" operations: [P] https://learn.microsoft.com/en-us/sysinternals/downloads/rammap

**Caveat:** I could not tell from strings alone which mask bits the one-click Boost sets by default. Confirming it would need decompiling (licence/EULA concerns) or tracing with ETW or Process Monitor while clicking Boost. Microsoft does not document the mechanism anywhere. The official page only says it "cleans up your system to free up space" [P] https://pcmanager.microsoft.com/en-us. Third-party guides say it also deletes temp files [S] https://pureinfotech.com/reduce-ram-usage-windows-11-pc-manager/.

### 2.2 Does it help or hurt? An honest assessment

- **Working-set trimming does not free "wasted" RAM.** Trimmed pages go to the standby or modified lists. The next touch is a soft fault, or a hard fault if the page has been repurposed by then. Microsoft documents that removed pages become transition pages that stay cached until they are repurposed [P] https://learn.microsoft.com/en-us/windows/win32/memory/working-set. The "RAM used" figure drops, but every trimmed app (including the game, Discord, the browser) faults its pages back in. You pay CPU now and get stalls later.
- **Purging the standby list throws away the file and page cache.** Windows has to re-read those pages from disk, which is a hard fault [P] (same page: hard faults are resolved "by reading page contents from the page's backing store"). For a game, this means texture and asset streams that were cached get re-read from NVMe. That is the opposite of a boost.
- **Flushing the modified list** forces dirty pages to be written to the pagefile or files right away. That is a burst of disk writes.
- **Mem Reduct's own author tags standby-list and modified-list purging as "freezes".** Mem Reduct leaves them out of its default mask and out of automatic cleaning unless the user opts in. The source says `REDUCT_MASK_FREEZES (REDUCT_STANDBYLIST | REDUCT_MODIFIEDLIST)`, and auto-clean does `mask &= ~REDUCT_MASK_FREEZES` [P] https://github.com/henrypp/memreduct/blob/master/src/main.c, https://github.com/henrypp/memreduct/blob/master/src/main.h
- **The one legitimate niche** is the ISLC-style "standby list grows until free memory hits zero, then the game stutters" problem. This is widely reported around Windows 10 1803–1809 [S] (Wagnardsoft ISLC forum; no Microsoft primary source acknowledges the bug). With a modern build and plenty of RAM, the memory manager repurposes standby pages cheaply. Purging only helps if a specific title shows the pathology. Measure first: watch "Free" vs "Standby" in RAMMap or Resource Monitor while stuttering.
- **Verdict: PC Manager's RAM boost is cosmetic at best and harmful at worst on a gaming PC.** It makes the RAM % in Task Manager go down and causes extra faults and disk I/O. Do **not** ship a one-click "boost" in v1. Optionally, later, add an *opt-in*, threshold-based standby purge (ISLC clone). Make it off by default, purge only the low-priority standby list first, and require an elevated helper.

### 2.3 PC Manager's other features: replicate or not?

| Feature | Already in Windows? | LiteTray |
|---|---|---|
| Startup app management | Yes. Settings > Apps > Startup and Task Manager > Startup apps | Skip |
| Temp/junk cleanup | Yes. Storage Sense / Disk Cleanup [P] https://support.microsoft.com/en-us/windows/manage-drive-space-with-storage-sense-654f6ada-7bfc-45e5-966b-e24aded96ad5 | Skip (at most a tray shortcut that opens Storage Sense) |
| Large-file / storage view | Yes. Settings > Storage | Skip |
| Kill background processes | Task Manager | Skip |
| Health check / threat scan | Defender | Skip |
| Pop-up blocking, default-browser protection, network/DNS repair | Partly | Skip (out of scope, high blast radius) |
| Memory boost | n/a | Skip in v1 (see 2.2) |

---

## 3. Candidate extra features

Effort scale: S < 2 days, M ≈ 1 week, L > 2 weeks, including edge cases.

| Feature | User value (this PC) | API | Admin? | Effort | Rec. |
|---|---|---|---|---|---|
| **Per-app volume mixer flyout** (EarTrumpet core) | High | `IAudioSessionManager2` + notifications [P] https://learn.microsoft.com/en-us/windows/win32/api/audiopolicy/nf-audiopolicy-iaudiosessionmanager2-registersessionnotification | No | M | **v1** |
| **Per-app output device** | High (game to headset, browser to speakers) | Undocumented `Windows.Media.Internal.AudioPolicyConfig` (see §1.1) | No | S (once the mixer exists) | **v1**, version-guarded |
| **Default output/input switching + hotkey** (SoundSwitch-style: headset ↔ speakers) | High | Undocumented `IPolicyConfig::SetDefaultEndpoint` [P] EarTrumpet IPolicyConfig.cs; hotkeys through `RegisterHotKey` [P] https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-registerhotkey | No | S | **v1** |
| **Global mic mute hotkey + tray overlay** | High (wireless headset, voice chat) | `IAudioEndpointVolume::SetMute` on the default capture endpoint [P] https://learn.microsoft.com/en-us/windows/win32/api/endpointvolume/nf-endpointvolume-iaudioendpointvolume-setmute; watch `OnNotify` to track changes made outside the app | No | S | **v1** |
| **Per-monitor brightness flyout + hotkeys** (DDC VCP 0x10) | High (2 external monitors) | dxva2 low-level VCP [P] https://learn.microsoft.com/en-us/windows/win32/api/lowlevelmonitorconfigurationapi/nf-lowlevelmonitorconfigurationapi-setvcpfeature | No | M | **v1** |
| Time-of-day brightness schedule | Medium | Timer + DDC; use `WM_POWERBROADCAST`/`WTS` session events to re-apply after sleep | No | S | later (v1.1) |
| Monitor input-source switch (VCP 0x60) | Low–medium (only useful with a 2nd source device) | `SetVCPFeature(0x60, value)`; values are monitor-specific (MCCS defines them, vendors deviate) | No | S | later |
| Keep-awake (PowerToys Awake) | Medium (downloads, streams) | `SetThreadExecutionState(ES_CONTINUOUS / ES_SYSTEM_REQUIRED / ES_DISPLAY_REQUIRED)` [P] https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-setthreadexecutionstate; PowerToys does the same [P] https://github.com/microsoft/PowerToys/blob/main/src/modules/awake/Awake/Core/Manager.cs | No | S | **v1** (trivial, high value per KB) |
| Power plan / power mode switching | Medium (gaming vs idle) | `PowerSetActiveScheme` [P] https://learn.microsoft.com/en-us/windows/win32/api/powersetting/nf-powersetting-powersetactivescheme. The Windows 11 "Power mode" slider is a separate overlay [P] https://learn.microsoft.com/en-us/windows-hardware/customize/desktop/customize-power-slider and its setter is undocumented. | No (scheme switch for current user) | S | later |
| Taskbar transparency (TranslucentTB) | Medium (cosmetic) | Needs Explorer injection + XAML TAP on Windows 11 (§1.2) | No, but injects | L, with ongoing maintenance | **skip in-process**. Recommend keeping TranslucentTB, or later ship an *optional, separate* plugin process |
| Taskbar auto-hide toggle (per state, e.g. while a game is fullscreen) | Low–medium | Documented `SHAppBarMessage(ABM_SETSTATE, ABS_AUTOHIDE)` [P] https://learn.microsoft.com/en-us/windows/win32/api/shellapi/nf-shellapi-shappbarmessage | No | S | later. Fully *hiding* (not auto-hide) needs window hacks on `Shell_TrayWnd`: skip |
| Night light / colour temperature | Low (Windows Night light exists) | Night light has no public API. The alternative is a gamma ramp, `SetDeviceGammaRamp` [P] https://learn.microsoft.com/en-us/windows/win32/api/wingdi/nf-wingdi-setdevicegammaramp, which fights with HDR, games and the GPU colour pipeline | No | M | skip |
| CPU/RAM/GPU readout in tray | Medium (gaming) | CPU: `GetSystemTimes`; RAM: `GlobalMemoryStatusEx`; GPU: PDH `\GPU Engine(*)\Utilization Percentage` (Task Manager's source [P] https://devblogs.microsoft.com/directx/gpus-in-the-task-manager/) or NVML | No | M (GPU via PDH costs measurable CPU; must poll ≥1 s and only when visible) | later (tooltip-only in v1 is fine: S) |
| Standby-list cleaner with threshold (ISLC-style) | Low (niche, see §2.2) | `NtSetSystemInformation(SystemMemoryListInformation, MemoryPurgeLowPriorityStandbyList / MemoryPurgeStandbyList)` [P] phnt | **Yes** (SeProfileSingleProcessPrivilege → elevated helper) | M (elevation + scheduled task + AV risk) | later, opt-in, off by default |
| One-click "RAM boost" | Negative | §2 | Yes | S | **skip** |

---

## 4. Risks and likely failure modes

| # | Risk | What breaks / why | Evidence | Mitigation |
|---|---|---|---|---|
| R1 | **Taskbar styling breaks on new builds; can crash Explorer** | TTB on Windows 11 depends on (a) DLL injection into explorer.exe, (b) XAML Diagnostics, (c) assumptions about the taskbar's XAML tree shape (`DesktopWindowXamlSource → RootGrid → Taskbar.TaskbarFrame`). Insider and servicing builds change the tree, so detection silently fails. Worse, a bad brush swap throws inside Explorer. | Insider/26H2 breakage fixed only in 2026.4 (25 Nov 2026) by changing tree matching from the parent to `XamlRoot().Content()`: [P] https://github.com/TranslucentTB/TranslucentTB/pull/1415, https://github.com/TranslucentTB/TranslucentTB/issues/1424 (26320.10003), https://github.com/TranslucentTB/TranslucentTB/issues/1387 (29698). Explorer crash 0xC000027B in Windows.UI.Xaml.dll on 24H2 26100.9711: [P] https://github.com/TranslucentTB/TranslucentTB/issues/1391. Secondary monitor not styled on 25H2: [P] https://github.com/TranslucentTB/TranslucentTB/issues/1321. Icon flicker after 24H2: [P] https://github.com/TranslucentTB/TranslucentTB/issues/1100. Canary breakage: [P] https://github.com/TranslucentTB/TranslucentTB/issues/1178 | **Keep it out of LiteTray v1.** Your build 26300 sits in the band that just broke. If you add it later: run it in a separate, crash-isolated helper; feature-detect per build; and offer a kill switch that restores the default appearance. |
| R2 | **IAudioPolicyConfig is undocumented and its IID has changed** | Windows used `2a59116d-6c4f-45e0-a74f-707e3fef9258` before build 21390, and `ab3d4648-e242-459f-b02f-541c70306324` from 21390 (21H2) on. The vtable has 19 placeholder slots before `SetPersistedDefaultAudioEndpoint`, so one inserted method crashes or misroutes calls. `IPolicyConfig` also had different IIDs on Windows 10 TH1/TH2. | [P] https://github.com/File-New-Project/EarTrumpet/blob/master/EarTrumpet/Interop/Helpers/AudioPolicyConfigFactory.cs, …/MMDeviceAPI/IAudioPolicyConfigFactoryVariantFor21H2.cs, …/IAudioPolicyConfigFactoryVariantForDownlevel.cs, …/Extensions/OperatingSystemExtensions.cs (`Version21H2 = 21390`), …/IPolicyConfig.cs | Select by build. **QueryInterface-probe** each known IID rather than trusting the build. Wrap calls in SEH/HRESULT checks and disable the feature (not the app) on failure. Add a self-test at startup (Get…Endpoint on own PID). Track EarTrumpet commits as an early-warning feed. |
| R3 | **Audio session callbacks: threading and COM** | Session notifications **only arrive if COM is initialised MTA on a non-UI thread**. New-session notifications are discarded until you call `IAudioSessionEnumerator::GetCount` once. Callbacks run on system threads, so touching UI from them deadlocks or races. Device add/remove storms (HDMI audio, Bluetooth headset reconnect) cause crashes. | [P] https://learn.microsoft.com/en-us/windows/win32/api/audiopolicy/nf-audiopolicy-iaudiosessionmanager2-registersessionnotification. EarTrumpet crash on HDMI switching: [P] https://github.com/File-New-Project/EarTrumpet/issues/1516. App missing after its redirected device disappears: [P] https://github.com/File-New-Project/EarTrumpet/issues/403. Bluetooth default not sticking: [P] https://github.com/File-New-Project/EarTrumpet/issues/1720. Per-device mute broken on 24H2: [P] https://github.com/File-New-Project/EarTrumpet/issues/1645 | Use a dedicated MTA audio thread that owns every Core Audio object. Callbacks only `PostMessage` to the UI thread. Never call Register/Unregister from inside a callback. Debounce device-change events (≈250 ms) and rebuild state. Hold `IAudioSessionControl` refs carefully (`OnSessionDisconnected`). Offer "reset all per-app routes" (`ClearAllPersistedApplicationDefaultEndpoints`). |
| R4 | **DDC/CI is slow, flaky and monitor-specific** | Each VCP get takes about 40 ms (Microsoft); the capabilities string "can take several seconds". Microsoft warns many monitors "don't fully implement" MCCS and that calls can cause "undefined monitor behavior". Some monitors use VCP 0x13 or 0x6B instead of 0x10. DDC can be disabled in the OSD or locked by game or eye-care modes. VGA/DVI and docks often lack DDC. AMD "Custom Colors" interferes. Twinkle Tray users report periodic input lag and CPU spikes. | [P] https://learn.microsoft.com/en-us/windows/win32/api/highlevelmonitorconfigurationapi/nf-highlevelmonitorconfigurationapi-getmonitorbrightness (≈40 ms + MCCS warning), https://learn.microsoft.com/en-us/windows/win32/api/lowlevelmonitorconfigurationapi/nf-lowlevelmonitorconfigurationapi-capabilitiesrequestandcapabilitiesreply (several seconds). Twinkle Tray README limitations (AMD Custom Colors, VGA/DVI, docks): [P] https://github.com/xanderfrangos/twinkle-tray. VCP overrides: [P] https://github.com/xanderfrangos/twinkle-tray/issues/1301. BenQ models unsupported despite DDC on: [P] https://github.com/xanderfrangos/twinkle-tray/issues/91, /issues/869. Keyboard lag every 30 min: [P] /issues/467. 99% CPU spikes: [P] /issues/478. Flicker / black screen: [P] /issues/686, /issues/1082 | Run every DDC call on **one worker thread per physical monitor**, never on the UI thread. Coalesce slider drags (send only the latest value, at most about every 100 ms). **Never poll.** Read once at startup and on resume or display change, and cache. Fetch the capabilities string lazily and cache it per EDID. Add a per-model VCP override table. Detect "write succeeded but readback unchanged" and mark the monitor read-only. **Test the BenQ ZOWIE XL specifically:** whether that model exposes DDC/CI at all is unverified, so check it on the device. |
| R5 | **Monitor enumeration / mapping on multi-GPU** (Ryzen iGPU + RTX) | Matching `GetPhysicalMonitorsFromHMONITOR` handles to `EnumDisplayDevices` order is not guaranteed, so brightness goes to the wrong monitor. Inactive or stale entries and topology changes (sleep, input switch, driver update) invalidate handles. A monitor on the motherboard (iGPU) output goes through the AMD driver's DDC path; one on the RTX goes through NVIDIA's. | [P] https://github.com/xanderfrangos/twinkle-tray/pull/1286. One HMONITOR can map to more than one physical monitor; you must call `DestroyPhysicalMonitors`: [P] https://learn.microsoft.com/en-us/windows/win32/api/physicalmonitorenumerationapi/nf-physicalmonitorenumerationapi-getphysicalmonitorsfromhmonitor | Map with `QueryDisplayConfig` + `DisplayConfigGetDeviceInfo` (source GDI name ↔ target device path / EDID) in a single snapshot, as Twinkle Tray now does. Key settings on EDID manufacturer + product + serial, not on index. Re-enumerate on `WM_DISPLAYCHANGE` / `WM_DEVICECHANGE`, debounced. |
| R6 | **Input-source switch (VCP 0x60) side effects** | Switching away mid-keypress leaves modifier keys "stuck". Values vary per vendor. | [P] https://github.com/xanderfrangos/twinkle-tray/issues/864 | Fire on key-*up* of the hotkey. Make values user-configurable. Defer the feature (later). |
| R7 | **Tray icon lost after explorer.exe restart; icon demoted to overflow** | Explorer restarts (crash, update, or TTB-induced) drop all icons. Apps must re-add on the registered `TaskbarCreated` message. Icons identified by `guidItem` are bound to the exe **path**. Moving the exe, or side-by-side versions, loses the user's "show in taskbar" setting, unless both binaries are Authenticode-signed by the same publisher. | [P] https://learn.microsoft.com/en-us/windows/win32/api/shellapi/ns-shellapi-notifyicondataw (Troubleshooting section). NIM_SETVERSION must be called after every NIM_ADD: [P] https://learn.microsoft.com/en-us/windows/win32/api/shellapi/nf-shellapi-shell_notifyiconw. EarTrumpet re-adds on `WM_TASKBARCREATED` and `SPI_SETWORKAREA`: [P] ShellNotifyIcon.cs. Icon disappearing / moving to overflow: [P] https://github.com/File-New-Project/EarTrumpet/issues/389, /issues/407 | `RegisterWindowMessage(L"TaskbarCreated")` → NIM_ADD + NIM_SETVERSION. Retry with backoff if NIM_ADD fails (Explorer not ready). Use a stable install path, a fixed GUID and a signed binary. Use a hidden top-level message window, not `HWND_MESSAGE`, which does not receive broadcasts. |
| R8 | **DPI / multi-monitor flyout placement** | Mixed DPI between the two monitors means wrong flyout size or position. The tray icon rect comes from `Shell_NotifyIconGetRect`. The taskbar can be on either monitor, and its position and edge vary. | EarTrumpet manually divides by taskbar DPI: [P] ShellNotifyIcon.cs line ~307. Blurry tray icon at 110% scaling: [P] https://github.com/File-New-Project/EarTrumpet/issues/495. Use `LoadIconMetric` for icons: [P] NOTIFYICONDATAW page | Declare **Per-Monitor V2** awareness in the manifest [P] https://learn.microsoft.com/en-us/windows/win32/hidpi/high-dpi-desktop-application-development-on-windows. Position from `Shell_NotifyIconGetRect` + `MonitorFromRect` + `GetDpiForMonitor`. Handle `WM_DPICHANGED`. Ship multi-size .ico files and re-render on DPI and theme change. |
| R9 | **Flicker / smoothness at 180 Hz; GPU wake-ups** | Animated flyouts and live meters keep DWM composing and wake the GPU. Peak meters polled at 60 Hz cost idle CPU. TTB-style taskbar brush changes caused icon flicker on 24H2. | [P] https://github.com/TranslucentTB/TranslucentTB/issues/1100. Twinkle Tray animation freezes every 60 s: [P] https://github.com/xanderfrangos/twinkle-tray/issues/1266 | Poll meters **only while the flyout is visible**, at ≤30 Hz, and stop timers on hide. Use DWM backdrop (`DwmSetWindowAttribute(DWMWA_SYSTEMBACKDROP_TYPE)`) [P] https://learn.microsoft.com/en-us/windows/win32/api/dwmapi/ne-dwmapi-dwmwindowattribute rather than custom per-frame blur. No animations on brightness changes. |
| R10 | **Startup at login and elevation** | The HKCU `Run` key needs no admin but cannot start elevated. If the main exe needs admin, a UAC prompt appears at every login (or the app silently fails). MSIX StartupTask can be disabled by policy (TTB's "Open at boot" is greyed out). Windows 11 Startup Apps can disable Run entries (StartupApproved). | Run keys: [P] https://learn.microsoft.com/en-us/windows/win32/setupapi/run-and-runonce-registry-keys. Task Scheduler logon trigger: [P] https://learn.microsoft.com/en-us/windows/win32/taskschd/logon-trigger-example--c---. TTB startup greyed / not sticking on 24H2: [P] README https://github.com/TranslucentTB/TranslucentTB, https://github.com/TranslucentTB/TranslucentTB/issues/1163 | **The main app is asInvoker and needs no admin** (everything in v1 is admin-free). Use the HKCU Run key. If the standby cleaner arrives later, ship it as a tiny separate helper registered once (with consent) as a scheduled task "Run with highest privileges" at logon, talking over a locked-down named pipe. |
| R11 | **Antivirus / SmartScreen false positives** | Unsigned exe + `NtSetSystemInformation` / `SetProcessWorkingSetSize` on other processes + DLL injection (if ever) looks like malware heuristics. New binaries also lack SmartScreen reputation. | TTB README warns that AV may flag it: [P] https://github.com/TranslucentTB/TranslucentTB. Twinkle Tray had files deleted by AV: [P] https://github.com/xanderfrangos/twinkle-tray/issues/879. SmartScreen reputation: [P] https://learn.microsoft.com/en-us/windows/security/operating-system-security/virus-and-threat-protection/microsoft-defender-smartscreen/ | Keep memory and injection code **out of the main binary**. Code-sign (e.g. Azure Trusted Signing [P] https://learn.microsoft.com/en-us/azure/trusted-signing/overview). Submit to Defender before release [P] https://www.microsoft.com/en-us/wdsi/filesubmission. Avoid packers. |
| R12 | **Single-instance and second-launch behaviour** | A second launch creates a duplicate tray icon or two DDC writers fighting over I²C. | EarTrumpet uses `Local\` named mutex: [P] SingleInstanceAppMutex.cs | Use a named mutex in `Local\`. On collision, `FindWindow` the existing message window and send "show flyout", then exit. |
| R13 | **Global hotkey conflicts / games** | `RegisterHotKey` fails if another app owns the combination (e.g. Discord, GeForce overlay). Some anti-cheat titles dislike low-level keyboard hooks. | [P] https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-registerhotkey | Use `RegisterHotKey` only (no `WH_KEYBOARD_LL`). Report "hotkey in use" in the UI. |
| R14 | **Sleep/resume and monitor power-cycle** | Monitors lose DDC state or ignore writes for a few seconds after wake. Brightness gets reverted. | Brightness reverted after inactivity: [P] https://github.com/xanderfrangos/twinkle-tray/issues/894. Freeze on hover after sleep: [P] https://github.com/xanderfrangos/twinkle-tray/issues/175 | On `PBT_APMRESUMEAUTOMATIC` / `GUID_CONSOLE_DISPLAY_STATE`, wait about 3–5 s, re-enumerate, then re-apply. |
| R15 | **Memory target (10–20 MB) erosion** | Electron gives about 440 MB (Twinkle Tray, 4–5 processes); WPF/.NET gives 80–90 MB. Any UI framework that loads XAML Islands or WebView2 blows the budget. | Twinkle Tray multi-process memory: [P] https://github.com/xanderfrangos/twinkle-tray/issues/879, /issues/1361 | Use plain Win32 + Direct2D/DirectWrite (or Rust `windows` crate + Win32), DWM Mica backdrop, and no runtime. Create the flyout lazily and destroy it on hide. Do **not** "fix" memory with self-trimming (`EmptyWorkingSet` on itself); that only moves the cost to page faults (§2.2). |

---

## 5. Licensing

| Project | License | Implication |
|---|---|---|
| EarTrumpet | **MIT with a non-standard preamble** that excludes three named entities (Yellow Elephant Productions, Tidal Media Inc., Articent Group LLC) from any rights. [P] https://github.com/File-New-Project/EarTrumpet/blob/master/LICENSE (GitHub reports it as `NOASSERTION`) | Reading is fine. Reusing code is fine with the copyright and permission notice, but the exclusion clause makes it not strictly OSI-MIT. Keep the full LICENSE text with any copied file. Interface definitions (GUIDs, vtable layouts) are facts about Windows and safe to re-derive. |
| TranslucentTB | **GPL-3.0** [P] https://github.com/TranslucentTB/TranslucentTB/blob/release/LICENSE.md | **Do not copy code** unless LiteTray is GPL-3.0 too. Studying the technique and re-implementing clean-room is fine. Linking or bundling its DLLs makes the combined work GPL. |
| Twinkle Tray | **MIT** (© 2020 Xander Frangos) [P] https://github.com/xanderfrangos/twinkle-tray/blob/master/LICENSE | Reuse allowed with the notice, including the DDC handle-mapping logic in ddcci.cc. Vendored sub-modules carry their own LICENSE files (e.g. node-active-window). Check each one. |
| Mem Reduct (reference for §2) | GPL-3.0 [P] https://github.com/henrypp/memreduct | Reference only. |
| phnt (NT headers) | MIT [P] https://github.com/winsiderss/phnt | Safe to use the headers for `NtSetSystemInformation` declarations. |
| PowerToys (Awake reference) | MIT [P] https://github.com/microsoft/PowerToys | Safe. |
| Microsoft PC Manager | Proprietary | Do not decompile or redistribute. Strings in §2 come from local inspection only. |

---

## 6. Recommended v1 scope (opinionated)

**Ship in v1. All of it runs without admin and uses no injection:**
1. **Audio flyout:** per-app volume and mute plus **per-app output device**, version-guarded `AudioPolicyConfig` with a feature kill switch.
2. **Default output/input device switching** from the tray menu, plus **one hotkey to cycle** headset ↔ speakers.
3. **Global mic-mute hotkey** with a tray-icon state overlay and an optional sound cue.
4. **Monitor brightness flyout** (DDC/CI VCP 0x10 with a per-model override), brightness up/down hotkeys, and "all monitors" linked mode. One worker thread per monitor, no polling.
5. **Keep-awake toggle** (`SetThreadExecutionState`), with an optional timer.
6. Infrastructure: Per-Monitor V2 DPI, `TaskbarCreated` recovery, single instance, HKCU Run-key autostart, light/dark theme, a signed binary, and an INI/JSON config.

**Defer (v1.1+):** time-of-day brightness schedule; power plan switching; CPU/RAM/GPU tray readout (put CPU/RAM in the tooltip in v1 if wanted); input-source switching (VCP 0x60); taskbar auto-hide toggle; opt-in ISLC-style standby purge through an elevated helper.

**Skip:** one-click "RAM boost" and working-set trimming; in-process taskbar transparency (keep TranslucentTB, or later a separate crash-isolated plugin); night light / gamma; PC Manager cleanup, startup, storage and security features (Windows already covers them).
