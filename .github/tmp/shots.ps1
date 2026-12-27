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
$extra=''
function Ini($lang){ Set-Content "$d\settings.ini" "[general]`nfirst_run_done = true`nprayer = true`nprayer_city = Makkah`nprayer_lang = $lang`npomodoro = true`ncheck_updates = false`n$extra" -Encoding ascii }
$exe='target\release\litetray.exe'
function Go($lang){ Ini $lang; $env:LITETRAY_DEMO=$demo; $p=Start-Process $exe -PassThru; Start-Sleep 4; for($i=0;$i -lt 30 -and (Win 'LiteTray Settings') -eq [IntPtr]::Zero;$i++){ Start-Sleep -Milliseconds 200 }; Start-Sleep 1; [W]::SetForegroundWindow((Win 'LiteTray Settings'))|Out-Null; $p }
function Put($h,$w,$hh){ [W]::ShowWindow($h,9)|Out-Null; [W]::SetWindowPos($h,[IntPtr]::Zero,[int](($SW-$w)/2),[int](($SH-60-$hh)/2),$w,$hh,4)|Out-Null; Start-Sleep -Milliseconds 900 }
function Park { [W]::SetCursorPos(1910,500)|Out-Null }

function Trans($v){ Set-ItemProperty $pk EnableTransparency $v -Type DWord -Force; [W]::Theme(); Start-Sleep -Milliseconds 1200 }
# The runner has no graphics card: Windows then leaves blur out unless told to do it anyway.
New-Item 'HKLM:\SOFTWARE\Microsoft\Windows\DWM' -Force -EA SilentlyContinue|Out-Null
Set-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows\DWM' ForceEffectMode 2 -Type DWord -Force
Stop-Process -Name dwm -Force; Start-Sleep 6; $log+="dwm: $((Get-Process dwm -EA SilentlyContinue).Count)"
$r=[W]::Mode(1920,1080); $log+="mode again: $r"; Start-Sleep 1
Trans 1
# Half white, half black, with some colour: the hardest ground for text.
$e=New-Object Drawing.Bitmap 1920,1080; $g=[Drawing.Graphics]::FromImage($e); $g.Clear([Drawing.Color]::White); $g.FillRectangle([Drawing.Brushes]::Black,960,0,960,1080); $g.FillRectangle([Drawing.Brushes]::Black,0,900,170,180); $g.FillRectangle([Drawing.Brushes]::White,1700,540,220,540); $e.Save("$t\edges.png",'Png'); $g.Dispose(); $e.Dispose()
$log+="dpi100: $([W]::Dpi(0))"
function All($lang){ $script:p=Go $lang; $s=Win 'LiteTray Settings'; [W]::ShowWindow($s,9)|Out-Null; [W]::SetWindowPos($s,[IntPtr]::Zero,372,8,890,1010,4)|Out-Null; Start-Sleep 1; Cmd 'look=0 page=0'; $h=(StripH).ToInt32(); Cmd "card=$h"; Start-Sleep 1; Cmd 'flyout=1'; Start-Sleep 1; $r=Rect (Win 'LiteTray'); $script:log+="menu $($r.l),$($r.t),$($r.r),$($r.b)"; $r=Rect (Win 'LiteTray Batteries'); $script:log+="card $($r.l),$($r.t),$($r.r),$($r.b)"; Park }
function State($n,$c){ Cmd $c; Start-Sleep -Milliseconds 300; Shot $n }
function Say($n,$c){ Cmd $c; Cmd 'bright=1'; Start-Sleep -Milliseconds 500; Shot $n 560 760 800 260 }
# ---- dark ----
Theme 0; Back 'wall'; Park; All 'en'
State 'dark-000' 'style=0 clear=0 colour=auto'
State 'dark-050' 'clear=50'
State 'dark-100' 'clear=100'
foreach($c in '3d7bff','2ec47a','ff5c8a','e0b13c'){ State "dark-$c" "clear=50 colour=$c" }
State 'dark-c040ff-100' 'clear=100 colour=c040ff'
State 'dark-c040ff-000' 'clear=0'
Cmd 'arabic=1'; Start-Sleep 1; State 'dark-ar-17b8c4-080' 'clear=80 colour=17b8c4'; Cmd 'arabic=0'
Cmd 'clear=50 colour=auto'
Trans 0; State 'dark-off-auto' 'clear=100'; State 'dark-off-blue' 'colour=3d7bff'; Trans 1; State 'dark-on-again' 'clear=100'
Stop-Process $p -Force; $p=Go 'en'; Cmd 'close=1'; foreach($c in '000 auto','050 auto','100 auto','050 3d7bff','050 ff5c8a','100 2ec47a'){ $a=$c.Split(' '); Say "note-dark-$($a[0])-$($a[1])" "clear=$([int]$a[0]) colour=$($a[1])"; Start-Sleep 1 }
Stop-Process $p -Force; Back 'edges'; Park; All 'en'
foreach($c in '000','050','100'){ State "edges-dark-$c" "clear=$([int]$c) colour=auto" }
State 'edges-dark-green-100' 'clear=100 colour=2ec47a'
foreach($k in 1,2,3){ Cmd "close=1 style=$k clear=100 colour=3d7bff"; foreach($w in 'bright','mic'){ Cmd "$w=1"; Start-Sleep -Milliseconds 400; Shot "edges-notice-$k-$w" 480 780 960 300 } }
Stop-Process $p -Force; Start-Sleep 1
# ---- light ----
Theme 1; Back 'wall'; Park; All 'en'
foreach($c in '000','050','100'){ State "light-$c" "style=0 clear=$([int]$c) colour=auto" }
foreach($c in '3d7bff','ff5c8a'){ State "light-$c" "clear=50 colour=$c" }
State 'light-2ec47a-100' 'clear=100 colour=2ec47a'
Stop-Process $p -Force; Back 'edges'; Park; All 'en'
foreach($c in '050','100'){ State "edges-light-$c" "clear=$([int]$c) colour=auto" }
Stop-Process $p -Force; Start-Sleep 1
# ---- maximized, and the real control with a real mouse, saved and there after a restart ----
Theme 0; Back 'wall'; Park
$p=Go 'en'; $s=Win 'LiteTray Settings'; [W]::ShowWindow($s,3)|Out-Null; Start-Sleep 2; Cmd 'page=0'; Cmd 'clear=100 colour=c040ff'; Start-Sleep 1; Shot 'max-c040ff-100'; Cmd 'clear=50 colour=auto'; Start-Sleep 1; Shot 'max-auto-050'
Cmd 'look=1 page=-1 clear=100'; Start-Sleep 1; Shot 'max-board-100'
Stop-Process $p -Force; Start-Sleep 1

# The app as it is, no sample data: a real mouse on the real control.
Remove-Item Env:LITETRAY_DEMO -EA SilentlyContinue
Set-Content "$d\settings.ini" "[general]
first_run_done = false
check_updates = false
" -Encoding ascii
function Mouse($x,$y){ [W]::SetCursorPos($x,$y)|Out-Null; Start-Sleep -Milliseconds 120 }
function Press($x,$y){ Mouse $x $y; [W]::mouse_event(2,0,0,0,[IntPtr]::Zero); Start-Sleep -Milliseconds 80; [W]::mouse_event(4,0,0,0,[IntPtr]::Zero); Start-Sleep -Milliseconds 500 }
function Said($n){ $script:log+="${n}: $((Select-String -Path "$d\settings.ini" -Pattern '^glass').Line -join ' | ')" }
$p=Start-Process $exe -PassThru; Start-Sleep 7
Get-Process SystemSettings -EA SilentlyContinue | Stop-Process -Force
$s=Win 'LiteTray Settings'; [W]::ShowWindow($s,9)|Out-Null; [W]::SetWindowPos($s,[IntPtr](-1),372,8,890,1010,0)|Out-Null; [W]::SetForegroundWindow($s)|Out-Null; Start-Sleep 1
Press 460 952; Start-Sleep 1; Shot 'real-1-before'; Said 'before'
Press 956 814; Start-Sleep -Milliseconds 300; Shot 'real-2-rose'; Start-Sleep 1; Said 'rose'
Mouse 945 918; [W]::mouse_event(2,0,0,0,[IntPtr]::Zero); foreach($x in 960,985,1010,1040,1070,1100){ Mouse $x 918 }; Shot 'real-3-dragging'; [W]::mouse_event(4,0,0,0,[IntPtr]::Zero); Start-Sleep -Milliseconds 700; Shot 'real-4-message'; Start-Sleep 1; Said 'dragged'
Press 1081 814; Start-Sleep 1; Shot 'real-5-own'; Said 'own'
Press 945 980; Start-Sleep 1; Said 'original pressed (below, after the strips opened)'; Shot 'real-6-original'
Mouse 700 400; foreach($k in 1..4){ [W]::SetWindowPos($s,[IntPtr](-1),372+$k*60,8,890,900,0)|Out-Null; Start-Sleep -Milliseconds 60 }; Shot 'real-7-moved'
$b=(Get-Process -Id $p.Id); $log+="memory private MB: $([math]::Round($b.PrivateMemorySize64/1MB,1))"
Stop-Process $p -Force; Start-Sleep 1; (Get-Content "$d\settings.ini") -replace '^glass = .*','glass = 90' | Set-Content "$d\settings.ini" -Encoding ascii; Said 'at restart'
$p=Start-Process $exe -PassThru; Start-Sleep 5; Start-Process $exe; Start-Sleep 2; Shot 'real-8-after-restart'; Said 'after restart'
Stop-Process $p -Force
Copy-Item "$d\log.txt" "$out\app-log.txt" -EA SilentlyContinue
if(Test-Path "$d\crash.txt"){ $log+='CRASH'; $log+=(Get-Content "$d\crash.txt" -TotalCount 30) }
$log | Set-Content "$out\log.txt" -Encoding utf8
exit 0
