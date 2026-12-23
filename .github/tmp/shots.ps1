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
$d="$env:APPDATA\LiteTray"; mkdir $d -Force|Out-Null; $env:LITETRAY_LOG='1'; $env:LITETRAY_KEEP_FLYOUT='1'
(New-Object -ComObject Shell.Application).MinimizeAll()
$script:back=$null
function Back($n){ if($script:back){ Stop-Process $script:back -Force -EA SilentlyContinue }; $script:back=Start-Process powershell -ArgumentList '-WindowStyle','Hidden','-ExecutionPolicy','Bypass','-File',"$t\back.ps1","$t\$n.png" -PassThru; Start-Sleep -Milliseconds 2500 }
function Cmd($c){ Remove-Item "$demo\done.txt" -EA SilentlyContinue; Set-Content "$demo\cmd.tmp" $c -Encoding ascii; Move-Item "$demo\cmd.tmp" "$demo\cmd.txt" -Force; for($i=0;$i -lt 60 -and !(Test-Path "$demo\done.txt");$i++){ Start-Sleep -Milliseconds 50 }; Start-Sleep -Milliseconds 700 }
function Rect($h){ $r=New-Object R; [W]::GetWindowRect($h,[ref]$r)|Out-Null; $r }
function Win($title){ [W]::FindWindow([NullString]::Value,$title) }
function Around($n,$h,$pad){ $r=Rect $h; $x=[math]::Max(0,$r.l-$pad); $y=[math]::Max(0,$r.t-$pad); $x2=[math]::Min($SW,$r.r+$pad); $y2=[math]::Min($SH,$r.b+$pad); $script:log+="${n}: window $($r.l),$($r.t),$($r.r),$($r.b) picture $x,$y,$x2,$y2"; Shot $n $x $y ($x2-$x) ($y2-$y) }
function StripH { $bar=[W]::FindWindow('Shell_TrayWnd',[NullString]::Value); [W]::FindWindowEx($bar,[IntPtr]::Zero,'LiteTrayStrip',[NullString]::Value) }
function StripShot($n){ $r=Rect (StripH); $script:log+="${n}: strip $($r.l),$($r.t),$($r.r),$($r.b)"; Shot $n 0 $r.t ([math]::Min($r.r+60,$SW)) ($r.b-$r.t) }
function Ini($lang){ Set-Content "$d\settings.ini" "[general]`nfirst_run_done = true`nprayer = true`nprayer_city = Makkah`nprayer_lang = $lang`npomodoro = true`ncheck_updates = false`n" -Encoding ascii }
$exe='target\release\litetray.exe'
function Go($lang){ Ini $lang; $env:LITETRAY_DEMO=$demo; $p=Start-Process $exe -PassThru; Start-Sleep 4; for($i=0;$i -lt 30 -and (Win 'LiteTray Settings') -eq [IntPtr]::Zero;$i++){ Start-Sleep -Milliseconds 200 }; Start-Sleep 1; [W]::SetForegroundWindow((Win 'LiteTray Settings'))|Out-Null; $p }
function Put($h,$w,$hh){ [W]::ShowWindow($h,9)|Out-Null; [W]::SetWindowPos($h,[IntPtr]::Zero,[int](($SW-$w)/2),[int](($SH-60-$hh)/2),$w,$hh,4)|Out-Null; Start-Sleep -Milliseconds 900 }
function Park { [W]::SetCursorPos(1910,500)|Out-Null }
Theme 0; Back 'wall'; Park
# ---- Settings, at 125 % ----
$log+="dpi125: $([W]::Dpi(1))"; Start-Sleep 3; Back 'wall'; Park
$p=Go 'en'; $s=Win 'LiteTray Settings'
Put $s 1196 874
Cmd 'look=1 page=-1'; Start-Sleep 1; Around 'board' $s 34
Cmd 'look=0 page=1'; Around 'sidebar-sound' $s 34
Cmd 'page=0'; Around 'sidebar-general' $s 34
Cmd 'page=3'; Around 'sidebar-batteries' $s 34
Cmd 'page=5'; Around 'sidebar-pomodoro' $s 34
$log+="dpi100: $([W]::Dpi(0))"; Start-Sleep 3; Stop-Process $p -Force; Back 'wall'; $p=Go 'en'; $s=Win 'LiteTray Settings'; Cmd 'look=1 page=-1'
[W]::ShowWindow($s,3)|Out-Null; [W]::SetWindowPos($s,[IntPtr](-1),0,0,0,0,3)|Out-Null; Park; Start-Sleep 3; $r=Rect $s; $log+="max: $($r.L),$($r.T),$($r.R),$($r.B)"; Shot 'board-max'
Cmd 'look=0 page=1'; Start-Sleep 1; Shot 'sidebar-max'
Stop-Process $p -Force; Start-Sleep 1
# ---- The menu, at 125 % ----
$log+="dpi125: $([W]::Dpi(1))"; Start-Sleep 3; Back 'wall'; $p=Go 'en'; Cmd 'close=1'; Park; Start-Sleep 1
foreach($k in 1,2){ Cmd 'flyout=1'; Start-Sleep 1; Around "menu-$k" (Win 'LiteTray') 30; Shot "menu-corner-$k" ($SW-900) 0 900 $SH; Cmd 'flyout=1'; Start-Sleep 1 }
Stop-Process $p -Force; Start-Sleep 1
# ---- Cards, notices and the taskbar, at 150 % ----
$log+="dpi150: $([W]::Dpi(2))"; Start-Sleep 3; Back 'wall'; Park
foreach($lang in 'en','ar'){
  $p=Go $lang; Cmd 'close=1'; Park; Start-Sleep -Milliseconds 500; $h=(StripH).ToInt32()
  StripShot "strip-$lang"; Cmd 'left=1112'; StripShot "strip-running-$lang"
  foreach($c in 'do=click','do=click','do=skip'){ Cmd $c; StripShot "strip-$lang-$($c.Substring(3))-$([Environment]::TickCount)" }; Cmd 'do=stop'; StripShot "strip-stopped-$lang"; Cmd 'do=click'
  Cmd 'left=2'; Start-Sleep 3; StripShot "strip-break-$lang"; $r=Rect ([W]::FindWindow('LiteTrayNotice',[NullString]::Value)); $log+="pomodoro notice $($r.l),$($r.t),$($r.r),$($r.b)"; Shot "pomodoro-notice-$lang" ([math]::Max(0,$SW/2-620)) ($SH-420) 1240 350
  Cmd 'do=stop'; StripShot "strip-finished-$lang"; Cmd 'do=click'; Cmd 'left=1112'
  Cmd "panel=$h"; Start-Sleep 1; Around "panel-$lang" (Win 'LiteTray Pomodoro') 30; Cmd "panel=$h"
  foreach($k in 0..2){ Cmd "pstyle=$k"; Cmd "pcard=$h"; Start-Sleep 1; Around "prayer-$lang-$k" (Win 'LiteTray Prayer Times') 30; if($k -eq 0){ $r=Rect (Win 'LiteTray Prayer Times'); Shot "corner-prayer-$lang" 0 ([math]::Max(0,$r.t-30)) 1000 ($SH-[math]::Max(0,$r.t-30)) }; Cmd "pcard=$h" }
  if($lang -eq 'en'){
    foreach($k in 0..4){ Cmd "bstyle=$k"; Cmd "card=$h"; Start-Sleep 1; Around "battery-$k" (Win 'LiteTray Batteries') 30; if($k -eq 0){ $r=Rect (Win 'LiteTray Batteries'); Shot 'corner-battery' 0 ([math]::Max(0,$r.t-30)) 1000 ($SH-[math]::Max(0,$r.t-30)) }; Cmd "card=$h" }
    foreach($k in 0..4){ foreach($w in 'bright','sound','mic'){ Cmd "style=$k"; Cmd "$w=1"; Shot "notice-$k-$w" ($SW/2-420) ($SH-560) 840 480 }; foreach($l in 'ar','en'){ Cmd "adhan=$l"; Shot "adhan-$k-$l" ($SW/2-420) ($SH-560) 840 480 } }
    Cmd 'flyout=1'; Start-Sleep 1; Around 'flyout' (Win 'LiteTray') 30
  }
  Stop-Process $p -Force; Start-Sleep 1
}
Copy-Item "$d\log.txt" "$out\app-log.txt" -EA SilentlyContinue
if(Test-Path "$d\crash.txt"){ $log+='CRASH'; $log+=(Get-Content "$d\crash.txt" -TotalCount 30) }
$log | Set-Content "$out\log.txt" -Encoding utf8
exit 0
