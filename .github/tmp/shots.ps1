$ErrorActionPreference='Continue'
Add-Type -AssemblyName System.Windows.Forms,System.Drawing
Add-Type -ReferencedAssemblies System.Drawing @"
using System;using System.Drawing;using System.Drawing.Imaging;using System.Diagnostics;using System.Runtime.InteropServices;
public struct R{public int l,t,r,b;}
public class W{[DllImport("user32.dll",CharSet=CharSet.Unicode)]public static extern IntPtr FindWindow(string c,string t);
 [DllImport("user32.dll")]public static extern bool ShowWindow(IntPtr h,int n);
 [DllImport("user32.dll")]public static extern bool GetWindowRect(IntPtr h,out R r);
 [DllImport("user32.dll")]public static extern IntPtr GetForegroundWindow();
 [DllImport("user32.dll")]public static extern bool SetWindowPos(IntPtr h,IntPtr a,int x,int y,int w,int hh,uint f);
 [DllImport("user32.dll")]public static extern bool SetProcessDPIAware();
 // How often a screen capture lacks the window: its bright page title, looked for as fast as captures go.
 public static string Watch(IntPtr h,int ms){R r;GetWindowRect(h,out r);var b=new Bitmap(300,60,PixelFormat.Format32bppRgb);var g=Graphics.FromImage(b);int n=0,gone=0,min=99999;var s=Stopwatch.StartNew();
  while(s.ElapsedMilliseconds<ms){g.CopyFromScreen(r.l+255,r.t+30,0,0,b.Size);n++;var d=b.LockBits(new Rectangle(0,0,300,60),ImageLockMode.ReadOnly,PixelFormat.Format32bppRgb);int c=0;unchecked{for(int y=0;y<60;y++)for(int x=0;x<300;x++){int p=Marshal.ReadInt32(d.Scan0,y*d.Stride+x*4);if((p&0xff)>235&&(p>>8&0xff)>235&&(p>>16&0xff)>235)c++;}}b.UnlockBits(d);if(c<min)min=c;if(c<100)gone++;}
  return n+" captures, window missing in "+gone+", fewest title pixels "+min;}}
"@
[W]::SetProcessDPIAware()|Out-Null
try{ Set-DisplayResolution -Width 1920 -Height 1080 -Force }catch{}
Start-Sleep 2
$out="$PWD\shots"; mkdir $out -Force|Out-Null; $log=@(); $t="$PWD\.github\tmp"; $b=[Windows.Forms.Screen]::PrimaryScreen.Bounds
function Shot($n){ $s=New-Object Drawing.Bitmap $b.Width,$b.Height; [Drawing.Graphics]::FromImage($s).CopyFromScreen($b.Location,[Drawing.Point]::Empty,$b.Size); $s.Save("$out\$n.png",'Png') }
Set-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize AppsUseLightTheme 0 -Type DWord -Force
$env:LITETRAY_LOG='1'; $d="$env:APPDATA\LiteTray"; mkdir $d -Force|Out-Null
(New-Object -ComObject Shell.Application).MinimizeAll()
$back=$null
function Back($n){ if($script:back){ Stop-Process $script:back -Force -EA SilentlyContinue }; $script:back=Start-Process powershell -ArgumentList '-WindowStyle','Hidden','-ExecutionPolicy','Bypass','-File',"$t\back.ps1","$t\$n.png" -PassThru; Start-Sleep -Milliseconds 2500 }
function App($exe,$do){ Set-Content "$d\settings.ini" "[general]`nfirst_run_done = false`nsettings_style = live`n" -Encoding ascii
 $p=Start-Process $exe -PassThru; Start-Sleep 5; Get-Process SystemSettings -EA SilentlyContinue | Stop-Process -Force; Start-Sleep -Milliseconds 700
 $h=[W]::FindWindow([NullString]::Value,'LiteTray Settings'); & $do $p $h; Stop-Process $p -Force -EA SilentlyContinue; Start-Sleep 1 }
Back 'code'
App 'old\litetray.exe' { param($p,$h) $script:log+="before the fix: front=$([W]::GetForegroundWindow() -eq $h) $([W]::Watch($h,12000))" }
App 'target\release\litetray.exe' { param($p,$h) $p.Refresh(); $c=$p.TotalProcessorTime.TotalMilliseconds
 $script:log+="after the fix: front=$([W]::GetForegroundWindow() -eq $h) $([W]::Watch($h,12000))"
 $p.Refresh(); $script:log+="cpu=$([math]::Round($p.TotalProcessorTime.TotalMilliseconds-$c))ms in 12s private=$([math]::Round($p.PrivateMemorySize64/1MB,1))MB ws=$([math]::Round($p.WorkingSet64/1MB,1))MB"
 Start-Sleep 15; $p.Refresh(); $script:log+="later: private=$([math]::Round($p.PrivateMemorySize64/1MB,1))MB ws=$([math]::Round($p.WorkingSet64/1MB,1))MB"
 Shot 'a-code'; Stop-Process $script:back -Force; $script:back=$null; Start-Sleep 5; Shot 'b-behind-changed'; $script:log+="front=$([W]::GetForegroundWindow() -eq $h)"
 [W]::SetWindowPos($h,[IntPtr]::Zero,700,260,0,0,0x15)|Out-Null; Start-Sleep 1; Shot 'c-moved'
 [W]::ShowWindow($h,3)|Out-Null; Start-Sleep 2; $p.Refresh(); $c=$p.TotalProcessorTime.TotalMilliseconds; Start-Sleep 10; $p.Refresh(); $script:log+="maximized: cpu=$([math]::Round($p.TotalProcessorTime.TotalMilliseconds-$c))ms in 10s private=$([math]::Round($p.PrivateMemorySize64/1MB,1))MB"; Shot 'd-max'
 [W]::ShowWindow($h,9)|Out-Null; Start-Sleep 12; $p.Refresh(); $script:log+="normal again: private=$([math]::Round($p.PrivateMemorySize64/1MB,1))MB ws=$([math]::Round($p.WorkingSet64/1MB,1))MB"
 $q=Start-Process notepad -PassThru; Start-Sleep 3; $n=(Get-Process notepad -EA SilentlyContinue | Select-Object -First 1).MainWindowHandle; [W]::SetWindowPos($n,[IntPtr]::Zero,300,200,900,600,0)|Out-Null; Start-Sleep 1; (New-Object -ComObject WScript.Shell).AppActivate($p.Id)|Out-Null; Start-Sleep 3; $script:log+="front again=$([W]::GetForegroundWindow() -eq $h)"; Shot 'e-busy' }
$log+=(Get-Content "$d\log.txt" -EA SilentlyContinue | Select-String 'glass')
if(Test-Path "$d\crash.txt"){ $log+='CRASH'; $log+=(Get-Content "$d\crash.txt" -TotalCount 20) }
$log | Set-Content "$out\log.txt"
exit 0
