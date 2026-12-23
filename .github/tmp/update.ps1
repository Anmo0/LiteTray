$ErrorActionPreference='Continue'
Add-Type -AssemblyName System.Windows.Forms,System.Drawing
Add-Type @"
using System;using System.Runtime.InteropServices;
public struct R{public int l,t,r,b;}
[StructLayout(LayoutKind.Sequential,CharSet=CharSet.Unicode)] public struct DM{[MarshalAs(UnmanagedType.ByValTStr,SizeConst=32)]public string n;public ushort sv,dv,sz,dx;public uint f;public int x,y;public uint o,fo;public short c,du,yr,tt,co;[MarshalAs(UnmanagedType.ByValTStr,SizeConst=32)]public string fn;public ushort lp;public uint bpp,w,h,fl,hz,a,b,cc,d,e,g,i,j;}
[StructLayout(LayoutKind.Sequential)] public struct ABD{public int cb;public IntPtr h;public uint m,e;public R r;public IntPtr l;}
public class W{
 [DllImport("user32.dll",CharSet=CharSet.Unicode)]public static extern IntPtr FindWindow(string c,string t);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)]public static extern IntPtr FindWindowEx(IntPtr p,IntPtr a,string c,string t);
 [DllImport("user32.dll")]public static extern bool ShowWindow(IntPtr h,int n);
 [DllImport("user32.dll")]public static extern bool SetForegroundWindow(IntPtr h);
 [DllImport("user32.dll")]public static extern bool GetWindowRect(IntPtr h,out R r);
 [DllImport("user32.dll")]public static extern bool IsWindowVisible(IntPtr h);
 [DllImport("user32.dll")]public static extern bool SetCursorPos(int x,int y);
 [DllImport("user32.dll")]public static extern bool SetWindowPos(IntPtr h,IntPtr a,int x,int y,int w,int hh,uint f);
 [DllImport("user32.dll")]public static extern bool SetProcessDpiAwarenessContext(IntPtr v);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)]public static extern bool EnumDisplaySettingsW(string d,int i,ref DM m);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)]public static extern int ChangeDisplaySettingsW(ref DM m,uint f);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)]public static extern IntPtr SendMessageTimeoutW(IntPtr h,uint m,IntPtr w,string l,uint f,uint t,out IntPtr r);
 [DllImport("user32.dll")]static extern int GetDisplayConfigBufferSizes(uint f,out uint p,out uint m);
 [DllImport("user32.dll")]static extern int QueryDisplayConfig(uint f,ref uint np,byte[] p,ref uint nm,byte[] m,IntPtr z);
 [DllImport("user32.dll")]static extern int DisplayConfigSetDeviceInfo(byte[] p);
 [DllImport("shell32.dll")]public static extern IntPtr SHAppBarMessage(uint m,ref ABD d);
 [DllImport("user32.dll")]public static extern bool PrintWindow(IntPtr h,IntPtr dc,uint f);
 [DllImport("user32.dll")]public static extern void mouse_event(uint f,int x,int y,uint d,IntPtr e);
 [DllImport("user32.dll")]public static extern IntPtr GetForegroundWindow();
 [DllImport("user32.dll",CharSet=CharSet.Unicode)]public static extern int GetClassName(IntPtr h,System.Text.StringBuilder s,int n);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)]public static extern int GetWindowText(IntPtr h,System.Text.StringBuilder s,int n);
 [DllImport("user32.dll")]public static extern bool PostMessage(IntPtr h,uint m,IntPtr w,IntPtr l);
 [DllImport("user32.dll")]public static extern void keybd_event(byte v,byte s,uint f,IntPtr e);
 [StructLayout(LayoutKind.Sequential)] struct NII{public int cb;public IntPtr h;public uint id;public Guid g;}
 [DllImport("shell32.dll")]static extern int Shell_NotifyIconGetRect(ref NII i,out R r);
 public static R Icon(IntPtr h){var n=new NII();n.cb=Marshal.SizeOf(typeof(NII));n.h=h;n.id=1;R r;Shell_NotifyIconGetRect(ref n,out r);return r;}
 public static string Front(){var h=GetForegroundWindow();var a=new System.Text.StringBuilder(200);var b=new System.Text.StringBuilder(200);GetClassName(h,a,200);GetWindowText(h,b,200);return a+" / "+b;}
 public static string Modes(){var s="";var m=new DM();m.sz=(ushort)Marshal.SizeOf(typeof(DM));for(int i=0;EnumDisplaySettingsW(null,i,ref m);i++)s+=m.w+"x"+m.h+" ";return s;}
 public static int Mode(uint w,uint h){var m=new DM();m.sz=(ushort)Marshal.SizeOf(typeof(DM));for(int i=0;EnumDisplaySettingsW(null,i,ref m);i++)if(m.w==w&&m.h==h)return ChangeDisplaySettingsW(ref m,0);return -99;}
 public static int Dpi(int rel){uint a,b;GetDisplayConfigBufferSizes(2,out a,out b);var p=new byte[72*a];var q=new byte[64*b];int e=QueryDisplayConfig(2,ref a,p,ref b,q,IntPtr.Zero);if(e!=0)return 1000+e;var k=new byte[24];BitConverter.GetBytes(-4).CopyTo(k,0);BitConverter.GetBytes(24).CopyTo(k,4);Array.Copy(p,0,k,8,12);BitConverter.GetBytes(rel).CopyTo(k,20);return DisplayConfigSetDeviceInfo(k);}
 public static void Theme(){IntPtr r;SendMessageTimeoutW((IntPtr)0xffff,0x1A,IntPtr.Zero,"ImmersiveColorSet",2,2000,out r);}
 public static void AutoHide(bool on){var d=new ABD();d.cb=Marshal.SizeOf(typeof(ABD));d.h=FindWindow("Shell_TrayWnd",null);d.l=(IntPtr)(on?1:2);SHAppBarMessage(10,ref d);}
}
"@

[W]::SetProcessDpiAwarenessContext([IntPtr](-4))|Out-Null
$root="$PWD"; $out="$root\shots"; mkdir $out -Force|Out-Null; $log="$out\log.txt"
function Say($s){ $s | Out-File $log -Append -Encoding utf8; Write-Host $s }
Say "mode: $([W]::Mode(1920,1080))"; Start-Sleep 2
function Shot($n,$x=0,$y=0,$w=1920,$h=1080){ $s=New-Object Drawing.Bitmap ([int]$w),([int]$h); $g=[Drawing.Graphics]::FromImage($s); $g.CopyFromScreen([int]$x,[int]$y,0,0,$s.Size); $s.Save("$out\$n.png",'Png'); $g.Dispose(); $s.Dispose() }
function Rect($h){ $r=New-Object R; [W]::GetWindowRect($h,[ref]$r)|Out-Null; $r }
function Key($v){ [W]::keybd_event($v,0,0,[IntPtr]::Zero); [W]::keybd_event($v,0,2,[IntPtr]::Zero); Start-Sleep -Milliseconds 300 }
function Click($x,$y){ [W]::SetCursorPos([int]$x,[int]$y)|Out-Null; [W]::mouse_event(1,1,0,0,[IntPtr]::Zero); Start-Sleep -Milliseconds 200; [W]::mouse_event(2,0,0,0,[IntPtr]::Zero); [W]::mouse_event(4,0,0,0,[IntPtr]::Zero); Start-Sleep -Milliseconds 400 }
$d="$env:APPDATA\LiteTray"; mkdir $d -Force|Out-Null; $env:LITETRAY_LOG='1'
(New-Object -ComObject Shell.Application).MinimizeAll()
function Msg { [W]::FindWindow('LiteTrayMsg',[NullString]::Value) }
# The tray icon's right-click menu, opened the way Windows opens it.
function Menu { [W]::SetCursorPos(1500,900)|Out-Null; [W]::PostMessage((Msg),0x8001,[IntPtr]::Zero,[IntPtr]0x7B)|Out-Null; Start-Sleep 1 }
function Mode($m){ Set-Content "$root\srv\mode.txt" $m -Encoding ascii }
function LogTail($from){ if(Test-Path "$d\log.txt"){ Get-Content "$d\log.txt" -Encoding utf8 | Select-Object -Skip $from } }
function LogLen { if(Test-Path "$d\log.txt"){ @(Get-Content "$d\log.txt").Count } else { 0 } }
function WaitLog($pat,$from,$secs){ for($i=0;$i -lt $secs*4;$i++){ if(LogTail $from | Select-String -SimpleMatch $pat){ return $true }; Start-Sleep -Milliseconds 250 }; $false }
function Stop-All { Get-Process | Where-Object { $_.ProcessName -like 'litetray*' } | Stop-Process -Force; Start-Sleep 1 }
function State($what,$exe){ $dir=Split-Path $exe; $p=Get-Process | Where-Object { $_.Path -eq $exe }
  Say "[$what] exe $((Get-Item $exe).VersionInfo.ProductVersion), same as the 2.0.0 build: $((Get-FileHash $exe).Hash -eq (Get-FileHash "$root\new\litetray.exe").Hash); running: $(@($p).Count) (responding $($p.Responding)); files: $((Get-ChildItem $dir).Name -join ', '); crash.txt: $(Test-Path "$d\crash.txt")" }
function Ini { $h=@{}; $sec=''; foreach($l in Get-Content "$d\settings.ini" -Encoding utf8){ if($l -match '^\[(.*)\]$'){ $sec=$Matches[1] } elseif($l -match '^(.*?) = ?(.*)$'){ $h["[$sec] $($Matches[1])"]=$Matches[2] } }; $h }
function Delta($a,$b){ foreach($k in ($a.Keys+$b.Keys | Sort-Object -Unique)){ if($a[$k] -cne $b[$k]){ Say "    $k : '$($a[$k])' -> '$($b[$k])'" } }; Say "    ($($a.Count) lines before, $($b.Count) after)" }
$old=@"
[general]
cycle_hotkey = Ctrl+Alt+D
brightness_link = true
first_run_done = true
last_setup = Sonar
tray_hidden = dongle,nova7
layout_fix = true
keep_wallpaper = true
sonar = true
voicemeeter = false
obs_sync = true
prayer = true
prayer_city = Jazan
prayer_lang = ar
iqama = 20,15,15,5,15
prayer_style = mihrab
check_updates = true
last_update_check = 0
mic_mute = true
mic_hotkey = Ctrl+Alt+N
headset_switch = true
headset_key = dongle
headset_name = GAMING DONGLE headset
headset_on = Sonar
headset_off = Monitor
sonar_keep = true
sonar_outputs = Arctis Nova 7 | VG27AQ3A
sonar_mics = Arctis Nova 7
battery_style = segments
low_battery = 25
pomodoro = true
pomodoro_focus = 40
pomodoro_break = 8
counter_size = 18

[setup Sonar]
default_id = {0.0.0.00000000}.{aaaaaaaa-0000-0000-0000-000000000001}
default_name = SteelSeries Sonar - Gaming
comms_id = {0.0.0.00000000}.{aaaaaaaa-0000-0000-0000-000000000002}
comms_name = SteelSeries Sonar - Chat
pins = release

[setup Monitor]
default_id = {0.0.0.00000000}.{aaaaaaaa-0000-0000-0000-000000000003}
default_name = VG27AQ3A
comms_id = {0.0.0.00000000}.{aaaaaaaa-0000-0000-0000-000000000003}
comms_name = VG27AQ3A
pins = keep

[monitor AUS27EF]
min = 10
max = 80

[obs Sonar]
scene = Record
audio = Game => SteelSeries Sonar - Gaming ; Discord => SteelSeries Sonar - Chat
"@
function Install($from,$to,$ini){ Stop-All; Remove-Item "$d\*" -Recurse -Force -EA SilentlyContinue; mkdir (Split-Path $to) -Force|Out-Null; Copy-Item $from $to -Force; [IO.File]::WriteAllText("$d\settings.ini",$ini) }

# ---- 0. The released app asks the real GitHub (nothing faked yet) ----
$real="$env:LOCALAPPDATA\Programs\LiteTray\litetray.exe"
Install "$root\rel\litetray.exe" $real $old; Start-Process $real '--update-now'; WaitLog 'Checked' 0 30|Out-Null; Say '0. real GitHub:'; LogTail 0 | Select-String updater | ForEach-Object { Say "    $_" }

# ---- From here this runner's github.com is the server above ----
Import-Certificate "$root\srv\cert.pem" -CertStoreLocation Cert:\LocalMachine\Root | Out-Null
$hosts="$env:WINDIR\System32\drivers\etc\hosts"; $keep=[IO.File]::ReadAllText($hosts)
Mode good; $py=Start-Process python -ArgumentList '-I',"$root\.github\tmp\server.py","$root\srv","$root\new" -PassThru -WindowStyle Hidden -RedirectStandardError "$out\server-err.txt"; Start-Sleep 2
[IO.File]::WriteAllText($hosts,$keep+"`r`n127.0.0.1 api.github.com`r`n127.0.0.1 github.com`r`n127.0.0.1 release-assets.githubusercontent.com`r`n"); ipconfig /flushdns|Out-Null
try {
# ---- A. 1.5.8 finds it by itself a minute after starting; the tray menu installs it ----
Install "$root\rel\litetray.exe" $real $old; Start-Process $real; Start-Sleep 5
Menu; Key 0x28; Key 0x28; Key 0x0D; Start-Sleep 3; $task=Get-ScheduledTask | Where-Object { $_.TaskName -like '*LiteTray*' }; Say "A. Start with Windows task: $($task.TaskName) -> $($task.Actions.Execute) $($task.Actions.Arguments)"
$t=[Diagnostics.Stopwatch]::StartNew(); $ok=WaitLog 'Available' 0 90; Say "A. offered by itself: $ok (after about $([int]$t.Elapsed.TotalSeconds + 9) s)"; Start-Sleep 2; Shot 'a1-offered'
$before=Ini; Copy-Item "$d\settings.ini" "$out\a-settings-before.txt"
Menu; Shot 'a2-menu' 1200 500 720 580; $n=LogLen; $t.Restart(); Key 0x55; if(!(WaitLog 'start: event loop' $n 40)){ Say 'A. the new one did not start' }; Say "A. from the press to the new one running: $($t.ElapsedMilliseconds) ms"
Start-Sleep 8; State 'A' $real; LogTail 0 | Select-String 'updater' | ForEach-Object { Say "    $_" }
$task=Get-ScheduledTask | Where-Object { $_.TaskName -like '*LiteTray*' }; Say "A. Start with Windows afterwards: $($task.State) $($task.Actions.Execute)"
Shot 'a3-after'
# Real clicks on the icon, so Windows gives the menu the focus as it does for a person.
Get-ChildItem 'HKCU:\Control Panel\NotifyIconSettings' -EA SilentlyContinue | Where-Object { (Get-ItemProperty $_.PSPath).ExecutablePath -like '*litetray*' } | ForEach-Object { Set-ItemProperty $_.PSPath IsPromoted 1 -Type DWord; Say "    icon settings: $((Get-ItemProperty $_.PSPath).ExecutablePath)" }; Start-Sleep 2
$i=[W]::Icon((Msg)); $ix=[int](($i.l+$i.r)/2); $iy=[int](($i.t+$i.b)/2); Say "A. icon at $ix,$iy"
Click $ix $iy; Start-Sleep 1; Shot 'a4-new-menu'; Say "A. front after a click on the icon: $([W]::Front())"; Click 960 300; Start-Sleep 1; Say "A. front after a click elsewhere: $([W]::Front())"; Shot 'a4b-elsewhere'
[W]::SetCursorPos($ix,$iy)|Out-Null; Start-Sleep -Milliseconds 300; [W]::mouse_event(8,0,0,0,[IntPtr]::Zero); [W]::mouse_event(16,0,0,0,[IntPtr]::Zero); Start-Sleep 1; Shot 'a4c-right-click' 1200 500 720 580; Key 0x28; Key 0x0D; Start-Sleep 3; Shot 'a5-new-settings'
$h=[W]::FindWindow([NullString]::Value,'LiteTray Settings'); Say "A. settings window: $(if($h -ne [IntPtr]::Zero){'open'}else{'NOT FOUND'})"
# 2.0.0 asked again: says it's the latest, and saves the settings as it read them.
Stop-All; $n=LogLen; Start-Process $real '--update-now'; WaitLog 'Checked' $n 30|Out-Null; Start-Sleep 1; LogTail $n | Select-String updater | ForEach-Object { Say "    again: $_" }
Say 'A. settings, 1.5.8 -> 2.0.0:'; Delta $before (Ini); Copy-Item "$d\settings.ini" "$out\a-settings-after.txt"; State 'A, end' $real

# ---- B. From Settings, as on the user's PC: too early, a damaged download, then for real ----
Mode building; Install "$root\rel\litetray.exe" $real ($old -replace 'last_update_check = 0','last_update_check = 4000000000' -replace 'mic_mute = true','mic_mute = false'); Start-Process $real; Start-Sleep 5; Menu; Key 0x28; Key 0x0D; Start-Sleep 3
$h=[W]::FindWindow([NullString]::Value,'LiteTray Settings'); $r=Rect $h; Say "B. settings at $($r.l),$($r.t) - $($r.r),$($r.b)"; Shot 'b1-settings'
$xy=@{}; if(Test-Path "$root\.github\tmp\points.txt"){ Get-Content "$root\.github\tmp\points.txt" | ForEach-Object { $a=$_ -split ' '; $xy[$a[0]]=@([int]$a[1],[int]$a[2]) } }
function Press($n){ if($xy[$n]){ Click ($r.l+$xy[$n][0]) ($r.t+$xy[$n][1]) } }
if($xy['check']){
 $n=LogLen; Press 'check'; WaitLog 'Checked' $n 20|Out-Null; Start-Sleep 1; Shot 'b2-too-early'; LogTail $n | Select-String updater | ForEach-Object { Say "    too early: $_" }
 Mode bad; $n=LogLen; Press 'check'; WaitLog 'Checked' $n 20|Out-Null; Start-Sleep 1; Shot 'b3-available'; Press 'update'; WaitLog 'InstallFailed' $n 30|Out-Null; Start-Sleep 1; Shot 'b4-damaged'; LogTail $n | Select-String updater | ForEach-Object { Say "    damaged: $_" }; State 'B, damaged' $real
 Mode good; $n=LogLen; Press 'update'; WaitLog 'start: event loop' $n 40|Out-Null; Start-Sleep 6; Shot 'b5-updated'; LogTail $n | Select-String updater | ForEach-Object { Say "    good: $_" }; State 'B, end' $real
}

# ---- C. A test build with glass and the look that was removed, under another name in Downloads ----
Mode good; $c="$env:USERPROFILE\Downloads\litetray-exe (1)\litetray (2).exe"
Install "$root\glass\litetray.exe" $c ($old -replace 'counter_size = 18',"counter_size = 18`nnotice_style = ring`nnotice_all = true`nsettings_style = pictures"); $before=Ini
Say "C. from $((Get-Item $c).VersionInfo.ProductVersion) test build"; $n=0; Start-Process $c '--update-now'; Start-Sleep 25; State 'C' $c; LogTail 0 | Select-String updater | ForEach-Object { Say "    $_" }
Menu; Key 0x28; Key 0x0D; Start-Sleep 3; Shot 'c1-settings'
Stop-All; $n=LogLen; Start-Process $c '--update-now'; WaitLog 'Checked' $n 30|Out-Null; Start-Sleep 1; Say 'C. settings, test build -> 2.0.0:'; Delta $before (Ini); State 'C, end' $c
} finally { [IO.File]::WriteAllText($hosts,$keep); ipconfig /flushdns|Out-Null; Stop-All; Stop-Process $py -Force -EA SilentlyContinue; Get-Content "$root\srv\requests.txt" | Out-File "$out\requests.txt" -Encoding utf8; Copy-Item "$d\log.txt" "$out\litetray-log.txt" -EA SilentlyContinue }
exit 0
