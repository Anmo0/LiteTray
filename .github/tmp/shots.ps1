$ErrorActionPreference='Continue'
Add-Type -AssemblyName System.Windows.Forms,System.Drawing
Add-Type @"
using System;using System.Runtime.InteropServices;
public class W{[DllImport("user32.dll",CharSet=CharSet.Unicode)]public static extern IntPtr FindWindow(string c,string t);
 [DllImport("user32.dll")]public static extern bool ShowWindow(IntPtr h,int n);
 [DllImport("user32.dll")]public static extern bool SetWindowPos(IntPtr h,IntPtr a,int x,int y,int w,int hh,uint f);
 [DllImport("user32.dll")]public static extern bool PostMessage(IntPtr h,uint m,IntPtr w,IntPtr l);
 [DllImport("user32.dll")]public static extern bool SetProcessDPIAware();}
"@
[W]::SetProcessDPIAware()|Out-Null
try{ Set-DisplayResolution -Width 1920 -Height 1080 -Force }catch{ "res: $_" }
Start-Sleep 2
$out="$PWD\shots"; mkdir $out -Force|Out-Null; $log=@()
$t="$PWD\.github\tmp"
$b=[Windows.Forms.Screen]::PrimaryScreen.Bounds; $log+="$b"
function Shot($n){ $s=New-Object Drawing.Bitmap $b.Width,$b.Height; [Drawing.Graphics]::FromImage($s).CopyFromScreen($b.Location,[Drawing.Point]::Empty,$b.Size); $s.Save("$out\$n.png",'Png') }
Set-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize AppsUseLightTheme 0 -Type DWord -Force
$env:LITETRAY_LOG='1'; $d="$env:APPDATA\LiteTray"; mkdir $d -Force|Out-Null
(New-Object -ComObject Shell.Application).MinimizeAll()
$back=$null
function Back($n){ if($script:back){ Stop-Process $script:back -Force -EA SilentlyContinue }; $script:back=Start-Process powershell -ArgumentList '-WindowStyle','Hidden','-ExecutionPolicy','Bypass','-File',"$t\back.ps1","$t\$n.png" -PassThru; Start-Sleep -Milliseconds 2500 }
function App($style,$scene,$do){ Set-Content "$d\settings.ini" "[general]`nfirst_run_done = false`nsettings_style = $style`npomodoro = true`n" -Encoding ascii
 $p=Start-Process target\release\litetray.exe -PassThru; Start-Sleep 5; Get-Process SystemSettings -EA SilentlyContinue | Stop-Process -Force; Start-Sleep -Milliseconds 700
 $h=[W]::FindWindow([NullString]::Value,'LiteTray Settings'); & $do $p $h; $p.Refresh(); $script:log+="$style over $scene h=$h exited=$($p.HasExited) private=$([math]::Round($p.PrivateMemorySize64/1MB,1))MB"
 Stop-Process $p -Force -EA SilentlyContinue }
foreach($s in 'code','white','busy','plain','dark','wall'){ Back $s
 foreach($k in 1,2,3){ $o=Start-Process target\release\examples\osd_preview.exe -ArgumentList "$k",'"Brightness 60%"','"Sonar output|Arctis Nova 7"' -PassThru -WindowStyle Hidden; Start-Sleep -Milliseconds 1100; Shot "n$k-$s"; if($s -eq 'busy'){ Start-Sleep -Milliseconds 1800; Shot "n$k-$s-2"; Start-Sleep -Milliseconds 2050; if($k -eq 1){ Shot 'gone' } }; $o.WaitForExit(6000)|Out-Null; $log+="notice $k $s cpu=$([math]::Round($o.TotalProcessorTime.TotalMilliseconds))ms code=$($o.ExitCode)" }
 $st=@{code='live';white='board';busy='pictures';plain='live';dark='live';wall='board'}[$s]
 App $st $s { param($p,$h) Shot "s-$st-$s" } }
Back 'real'
App 'live' 'real' { param($p,$h) Shot 's-live-real'
 [W]::SetWindowPos($h,[IntPtr]::Zero,700,260,0,0,0x15)|Out-Null; Start-Sleep -Milliseconds 900; Shot 's-live-real-moved'
 [W]::ShowWindow($h,3)|Out-Null; Start-Sleep -Milliseconds 1200; Shot 's-live-real-max'
 $p.Refresh(); $script:log+="maximized private=$([math]::Round($p.PrivateMemorySize64/1MB,1))MB"
 [W]::ShowWindow($h,9)|Out-Null; Start-Sleep 2
 $p.Refresh(); $c=$p.TotalProcessorTime.TotalMilliseconds; Start-Sleep 15; $p.Refresh(); $script:log+="settings open, still: cpu=$([math]::Round($p.TotalProcessorTime.TotalMilliseconds-$c))ms in 15s, private=$([math]::Round($p.PrivateMemorySize64/1MB,1))MB"
 [W]::PostMessage($h,0x10,[IntPtr]::Zero,[IntPtr]::Zero)|Out-Null; Start-Sleep 5; Shot 'closed'
 $p.Refresh(); $c=$p.TotalProcessorTime.TotalMilliseconds; Start-Sleep 15; $p.Refresh(); $script:log+="settings closed: cpu=$([math]::Round($p.TotalProcessorTime.TotalMilliseconds-$c))ms in 15s, private=$([math]::Round($p.PrivateMemorySize64/1MB,1))MB" }
App 'pictures' 'real' { param($p,$h) Shot 's-pictures-real'; [W]::ShowWindow($h,3)|Out-Null; Start-Sleep -Milliseconds 1200; Shot 's-pictures-real-max' }
App 'board' 'real' { param($p,$h) Shot 's-board-real'; [W]::ShowWindow($h,3)|Out-Null; Start-Sleep -Milliseconds 1200; Shot 's-board-real-max' }
Set-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize AppsUseLightTheme 1 -Type DWord -Force
App 'live' 'light real' { param($p,$h) Shot 's-live-light' }
if($back){ Stop-Process $back -Force -EA SilentlyContinue }
$log+=(Get-Content "$d\log.txt" -EA SilentlyContinue | Select-Object -Last 6)
if(Test-Path "$d\crash.txt"){ $log+='CRASH'; $log+=(Get-Content "$d\crash.txt" -TotalCount 20) }
$log | Set-Content "$out\log.txt"
exit 0
