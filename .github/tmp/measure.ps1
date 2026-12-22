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
 public static string Front(){var h=GetForegroundWindow();var a=new System.Text.StringBuilder(200);var b=new System.Text.StringBuilder(200);GetClassName(h,a,200);GetWindowText(h,b,200);return a+" / "+b;}
 public static string Modes(){var s="";var m=new DM();m.sz=(ushort)Marshal.SizeOf(typeof(DM));for(int i=0;EnumDisplaySettingsW(null,i,ref m);i++)s+=m.w+"x"+m.h+" ";return s;}
 public static int Mode(uint w,uint h){var m=new DM();m.sz=(ushort)Marshal.SizeOf(typeof(DM));for(int i=0;EnumDisplaySettingsW(null,i,ref m);i++)if(m.w==w&&m.h==h)return ChangeDisplaySettingsW(ref m,0);return -99;}
 public static int Dpi(int rel){uint a,b;GetDisplayConfigBufferSizes(2,out a,out b);var p=new byte[72*a];var q=new byte[64*b];int e=QueryDisplayConfig(2,ref a,p,ref b,q,IntPtr.Zero);if(e!=0)return 1000+e;var k=new byte[24];BitConverter.GetBytes(-4).CopyTo(k,0);BitConverter.GetBytes(24).CopyTo(k,4);Array.Copy(p,0,k,8,12);BitConverter.GetBytes(rel).CopyTo(k,20);return DisplayConfigSetDeviceInfo(k);}
 public static void Theme(){IntPtr r;SendMessageTimeoutW((IntPtr)0xffff,0x1A,IntPtr.Zero,"ImmersiveColorSet",2,2000,out r);}
 public static void AutoHide(bool on){var d=new ABD();d.cb=Marshal.SizeOf(typeof(ABD));d.h=FindWindow("Shell_TrayWnd",null);d.l=(IntPtr)(on?1:2);SHAppBarMessage(10,ref d);}
}
"@
[W]::SetProcessDpiAwarenessContext([IntPtr](-4))|Out-Null
$out="$PWD\shots"; mkdir $out -Force|Out-Null; $script:log=@(); $t="$PWD\.github\tmp"; $demo="$PWD\demo"; mkdir $demo -Force|Out-Null
$r=[W]::Mode(1920,1080); $log+="1920x1080: $r"; if($r -ne 0){ try{ Set-DisplayResolution -Width 1920 -Height 1080 -Force }catch{} }
Start-Sleep 2
$b=[Windows.Forms.Screen]::PrimaryScreen.Bounds; $m=New-Object DM; $m.sz=[Runtime.InteropServices.Marshal]::SizeOf([type][DM]); [W]::EnumDisplaySettingsW([NullString]::Value,-1,[ref]$m)|Out-Null; $SW=[int]$m.w; $SH=[int]$m.h; $log+="screen $SW x $SH"
function Shot($n,$x=0,$y=0,$w=$SW,$h=$SH){ $s=New-Object Drawing.Bitmap ([int]$w),([int]$h); $g=[Drawing.Graphics]::FromImage($s); $g.CopyFromScreen([int]$x,[int]$y,0,0,$s.Size); $s.Save("$out\$n.png",'Png'); $g.Dispose(); $s.Dispose() }
$pk='HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'
function Theme($a){ Set-ItemProperty $pk AppsUseLightTheme $a -Type DWord -Force; Set-ItemProperty $pk SystemUsesLightTheme $a -Type DWord -Force; [W]::Theme(); Start-Sleep -Milliseconds 900 }
$d="$env:APPDATA\LiteTray"; mkdir $d -Force|Out-Null; $env:LITETRAY_LOG='1'
(New-Object -ComObject Shell.Application).MinimizeAll()
$script:back=$null
function Back($n){ if($script:back){ Stop-Process $script:back -Force -EA SilentlyContinue }; $script:back=Start-Process powershell -ArgumentList '-WindowStyle','Hidden','-ExecutionPolicy','Bypass','-File',"$t\back.ps1","$t\$n.png" -PassThru; Start-Sleep -Milliseconds 2500 }
function Cmd($c){ Remove-Item "$demo\done.txt" -EA SilentlyContinue; Set-Content "$demo\cmd.tmp" $c -Encoding ascii; Move-Item "$demo\cmd.tmp" "$demo\cmd.txt" -Force; for($i=0;$i -lt 60 -and !(Test-Path "$demo\done.txt");$i++){ Start-Sleep -Milliseconds 50 }; Start-Sleep -Milliseconds 350; $script:log+="[$c] $(Get-Content "$demo\done.txt" -Encoding utf8 -EA SilentlyContinue)" }
function Say($s){ $script:log+=$s }
function Rect($h){ $r=New-Object R; [W]::GetWindowRect($h,[ref]$r)|Out-Null; $r }
function Panel { [W]::FindWindow([NullString]::Value,'LiteTray Pomodoro') }
function Open { [W]::IsWindowVisible((Panel)) }
function StripRect { $bar=[W]::FindWindow('Shell_TrayWnd',[NullString]::Value); $s=[W]::FindWindowEx($bar,[IntPtr]::Zero,'LiteTrayStrip',[NullString]::Value); Rect $s }
function MouseTo($x,$y){ [W]::SetCursorPos([int]$x,[int]$y)|Out-Null; [W]::mouse_event(1,1,0,0,[IntPtr]::Zero); Start-Sleep -Milliseconds 150 }
function Click($x,$y,$right=$false){ MouseTo $x $y; if($right){ [W]::mouse_event(8,0,0,0,[IntPtr]::Zero); [W]::mouse_event(16,0,0,0,[IntPtr]::Zero) } else { [W]::mouse_event(2,0,0,0,[IntPtr]::Zero); [W]::mouse_event(4,0,0,0,[IntPtr]::Zero) }; Start-Sleep -Milliseconds 500 }
function Key($v,$shift=$false){ if($shift){[W]::keybd_event(16,0,0,[IntPtr]::Zero)}; [W]::keybd_event($v,0,0,[IntPtr]::Zero); [W]::keybd_event($v,0,2,[IntPtr]::Zero); if($shift){[W]::keybd_event(16,0,2,[IntPtr]::Zero)}; Start-Sleep -Milliseconds 250 }
function Counter($hold=$false){ $s=StripRect; $x=$s.r-28*$script:Z; $y=($s.t+$s.b)/2; if(!$hold){ Click $x $y; return }; MouseTo $x $y; [W]::mouse_event(2,0,0,0,[IntPtr]::Zero); Start-Sleep -Milliseconds 700; [W]::mouse_event(4,0,0,0,[IntPtr]::Zero); Start-Sleep -Milliseconds 500 }
function Strip($n){ $s=StripRect; Shot $n 0 $s.t ([math]::Min(460*$script:Z,$SW)) ($s.b-$s.t) }
function Corner($n){ Shot $n 0 ($SH-[math]::Min($SH,520*$script:Z)) (520*$script:Z) ([math]::Min($SH,520*$script:Z)) }
# A point of the panel in its own units (Arabic: counted from the right).
function In($x,$y,$right=$false){ $r=Rect (Panel); Click ($r.r-$x*$script:Z) ($r.t+$y*$script:Z) $right; Say "  panel click $x,$y in $($r.l),$($r.t),$($r.r),$($r.b)" }
function NoticeWin { [W]::FindWindow('LiteTrayNotice',[NullString]::Value) }
function Notice($n){ $h=NoticeWin; if($h -eq [IntPtr]::Zero){ Say "NO NOTICE for $n"; Shot $n; return }; $r=Rect $h; Say "notice ${n}: $($r.l),$($r.t),$($r.r),$($r.b) front=$([W]::Front())"; Shot $n ([math]::Max(0,$r.l-60)) ([math]::Max(0,$r.t-60)) ([math]::Min($SW,$r.r-$r.l+120)) ([math]::Min($SH-$r.t+60,$r.b-$r.t+220)) }
# A press on the notice, from its left edge.
function OnNotice($fx,$press=$true){ $r=Rect (NoticeWin); $x=$r.l+40*$script:Z+$fx*($r.r-$r.l-80*$script:Z); $y=($r.t+$r.b)/2; if($press){ Click $x $y } else { MouseTo $x $y; Start-Sleep -Milliseconds 300 } }
$script:Z=1.0
$exe='new\litetray.exe'
Set-Content "$d\settings.ini" "[general]`nfirst_run_done = true`nprayer = true`nprayer_city = Riyadh`nprayer_lang = ar`npomodoro = true`ncheck_updates = false`n" -Encoding ascii
Theme 0; MouseTo 960 300
# ---- What a timer that is off, waiting, running or open costs ----
function Cost($n,$p){ $c0=(Get-Process -Id $p.Id).TotalProcessorTime.TotalMilliseconds; $s=(Get-Counter '\Thread(litetray*)\Context Switches/sec' -SampleInterval 12 -MaxSamples 1 -EA SilentlyContinue).CounterSamples | Measure-Object CookedValue -Sum; $q=Get-Process -Id $p.Id; Say "${n}: $([math]::Round($s.Sum,1)) wakes/s, $([math]::Round($q.TotalProcessorTime.TotalMilliseconds-$c0)) ms CPU in 12 s, $([math]::Round($q.PrivateMemorySize64/1MB,1)) MB" }
function Ini2($pom){ Set-Content "$d\settings.ini" "[general]`nfirst_run_done = true`nprayer = false`npomodoro = $pom`ncheck_updates = false`n" -Encoding ascii }
foreach($e in @(@('1.5.8','rel\litetray.exe'),@('new',$exe))){ Ini2 'false'; $p=Start-Process $e[1] -PassThru; Start-Sleep 22; Cost "$($e[0]), timer off" $p; Stop-Process $p -Force; Start-Sleep 1 }
# The build to hand over, end to end, with Do not disturb still on: one real minute.
Ini2 'true'; Add-Content "$d\settings.ini" 'pomodoro_focus = 1'; $p=Start-Process $exe -PassThru; Start-Sleep 5; Counter; $k=[Diagnostics.Stopwatch]::StartNew(); MouseTo 960 300; Start-Sleep -Milliseconds (62500-$k.ElapsedMilliseconds); Shot 'e1-new-after-a-minute'; Notice 'e2-new'; Strip 'e3-new'; Stop-Process $p -Force; Start-Sleep 1
Ini2 'true'; $p=Start-Process $exe -PassThru; Start-Sleep 22; Cost 'new, on and waiting' $p; Counter; MouseTo 960 300; Cost 'new, running' $p; Counter $true; Say "open $(Open)"; Cost 'new, running with the controls open' $p; Key 27; Start-Sleep 1; Cost 'new, running, controls closed again' $p; Stop-Process $p -Force
# ---- The released version once more, with Do not disturb turned off ----
Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes
[W]::keybd_event(0x5B,0,0,[IntPtr]::Zero); [W]::keybd_event(0x4E,0,0,[IntPtr]::Zero); [W]::keybd_event(0x4E,0,2,[IntPtr]::Zero); [W]::keybd_event(0x5B,0,2,[IntPtr]::Zero); Start-Sleep 3; Shot 'd0-center'
$all=[Windows.Automation.AutomationElement]::RootElement.FindAll('Descendants',[Windows.Automation.Condition]::TrueCondition)
foreach($x in $all){ try{ $n=$x.Current.Name; if($n -match 'disturb|quiet'){ Say "found '$n' $($x.Current.ControlType.ProgrammaticName)"; $tp=$null; if($x.TryGetCurrentPattern([Windows.Automation.TogglePattern]::Pattern,[ref]$tp)){ Say "toggle state $($tp.Current.ToggleState)"; if($tp.Current.ToggleState -eq 'On'){ $tp.Toggle(); Start-Sleep 1; Say "now $($tp.Current.ToggleState)" } } elseif($x.TryGetCurrentPattern([Windows.Automation.InvokePattern]::Pattern,[ref]$tp)){ $tp.Invoke(); Say 'pressed' } } }catch{} }
Shot 'd1-center'; Key 27; Start-Sleep 1
(Get-Content "$d\settings.ini") + 'pomodoro_focus = 1' | Set-Content "$d\settings.ini" -Encoding ascii
$p=Start-Process 'rel\litetray.exe' -PassThru; Start-Sleep 5; Counter; $k=[Diagnostics.Stopwatch]::StartNew(); MouseTo 960 300; foreach($at in 61,63,66){ Start-Sleep -Milliseconds ([math]::Max(0,$at*1000-$k.ElapsedMilliseconds)); Shot "d2-t$at" }; Stop-Process $p -Force
$log | Set-Content "$out\log2.txt" -Encoding utf8
exit 0
