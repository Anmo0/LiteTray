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
$exe='target\release\litetray.exe'
Set-Content "$d\settings.ini" "[general]`nfirst_run_done = true`nprayer = true`nprayer_city = Riyadh`nprayer_lang = ar`npomodoro = true`ncheck_updates = false`n" -Encoding ascii
Theme 0; Back 'code'; $env:LITETRAY_DEMO=$demo
# ---- The very first opening of a fresh start, closed four ways ----
foreach($k in 'Esc','click outside','another window','long hold then Esc'){ $p=Start-Process $exe -PassThru; Start-Sleep 5; Click 1200 400; if($k -like 'long*'){ $s=StripRect; MouseTo ($s.r-28) (($s.t+$s.b)/2); [W]::mouse_event(2,0,0,0,[IntPtr]::Zero); Start-Sleep -Milliseconds 2200; [W]::mouse_event(4,0,0,0,[IntPtr]::Zero) } else { Counter $true }; Start-Sleep -Milliseconds 600; $o=Open; $g=[W]::Front(); if($k -like '*Esc'){ Key 27 } elseif($k -eq 'click outside'){ Click 1200 400 } else { $s=StripRect; Click ($s.l+60) (($s.t+$s.b)/2) }; Say "fresh: opened $o front [$g] after $k open $(Open) front [$([W]::Front())]"; Stop-Process $p -Force; Start-Sleep 1 }
$p=Start-Process $exe -PassThru; Start-Sleep 5
$w=[Diagnostics.Stopwatch]::StartNew()
# ---- The counter and its controls, with a real mouse and keyboard ----
Strip 'c1-ready'; $s=StripRect; Click ($s.l+60) (($s.t+$s.b)/2); Say "prayer card front: $([W]::Front())"; Shot 'q-prayer' 0 300 520 780; Click 1200 400; Counter; Strip 'c2-focus'; Start-Sleep -Milliseconds 1000; Strip 'c2b-focus'; Start-Sleep -Milliseconds 1000; Strip 'c2c-focus'; Cmd 'ends=1104'
Counter $true; Start-Sleep -Milliseconds 700; Say "opened $(Open), front $([W]::Front())"; Corner 'p1-focus'; $r=Rect (Panel); $s=StripRect; Say "panel $($r.l),$($r.t),$($r.r),$($r.b) strip $($s.l),$($s.t),$($s.r),$($s.b)"
Key 9; Key 9; Key 9; Corner 'p2-tabbed'; Key 27; Say "after Esc open: $(Open)"
Counter $true; Say "open again: $(Open)"; Click 1200 400; Say "after a click outside open: $(Open)"
Counter $true; In 170 164; Cmd 'x=1'; Corner 'p3-paused'; Strip 'c3-paused'
In 296 67; Cmd 'x=1'; In 308 288; Cmd 'x=1'; Corner 'p4-longer'; Say ((Get-Content "$d\settings.ini") -match 'pomodoro' -join ' ; ')
In 170 164; In 170 387; Start-Sleep 1; Cmd 'x=1'; $h=[W]::FindWindow([NullString]::Value,'LiteTray Settings'); $r=Rect $h; Shot 's1-settings' ([math]::Max(0,$r.l)) ([math]::Max(0,$r.t)) ($r.r-$r.l) ([math]::Min($SH,$r.b)-[math]::Max(0,$r.t))
Counter $true; In 308 332; Cmd 'x=1'; Shot 's2-both'; Cmd 'close=1'
# ---- The end of a focus and of a break ----
Click 1200 400; Cmd 'ends=2'; Say "front before: $([W]::Front())"; Start-Sleep 3; Shot 'n1-focus-over-full'; Notice 'n1-focus-over'; Strip 'c4-break'
Cmd 'notice=1'; Shot 'n2-other-notice' 460 700 1000 380; Start-Sleep 4; Notice 'n3-back-after-it'
OnNotice 0.27 $false; Notice 'n4-hover'; OnNotice 0.27; Cmd 'x=1'; Say "notice gone: $((NoticeWin) -eq [IntPtr]::Zero)"
Cmd 'ends=1'; Start-Sleep 2; OnNotice 0.52; Cmd 'x=1'; Cmd 'ends=1'; Start-Sleep 2; Notice 'n5-break-over'; Strip 'c5-finished'; Counter $true; Corner 'p5-finished'; Key 27
OnNotice 0.3; Cmd 'x=1'; Strip 'c6-started-from-notice'
Counter $true; In 275 219; Cmd 'x=1'; Corner 'p6-stopped'; Strip 'c7-stopped'; Key 27
$s=StripRect; Counter; Cmd 'after-click=1'; Click ($s.r-28) (($s.t+$s.b)/2) $true; Cmd 'after-right-click=1'; Say "right-click opened controls: $(Open)"
Counter; Cmd 'x=1'; Counter $true; Say "held: $(Open)"; Counter $true; Say "held again (closes): $(Open)"; Cmd 'still-running=1'
# ---- Asleep past everything ----
Cmd 'do=stop do=click slept=-36000'; [W]::PostMessage([W]::FindWindow('LiteTrayMsg',[NullString]::Value),0x218,[IntPtr]0x12,[IntPtr]::Zero)|Out-Null; Start-Sleep 5; Notice 'n6-slept'; Cmd 'x=1'
# ---- Every look, two backgrounds ----
foreach($bg in 'code','wall'){ Back $bg; foreach($st in 1,2,3,4){ Cmd "do=stop style=$st do=click ends=1"; Start-Sleep 2; Notice "look-$bg-$st" } }
Cmd 'do=stop style=0 lang=en do=click ends=1'; Start-Sleep 2; Notice 'n7-english'; Counter $true; Corner 'p7-english'; Strip 'c8-english'; Key 27; Cmd 'do=stop lang=ar'
# ---- Behind nothing: a full-screen window in front ----
$full=Start-Process powershell -ArgumentList '-WindowStyle','Hidden','-Command','Add-Type -AssemblyName System.Windows.Forms; $f=New-Object Windows.Forms.Form; $f.FormBorderStyle=0; $f.StartPosition=0; $f.Bounds=[Windows.Forms.Screen]::PrimaryScreen.Bounds; $f.BackColor=''DarkSlateGray''; $f.TopMost=$true; $f.Add_Shown({$f.Activate()}); [Windows.Forms.Application]::Run($f)' -PassThru
Start-Sleep 4; Click 900 300; Cmd 'do=click ends=2'; Start-Sleep 3; Shot 'n8-over-fullscreen'; Notice 'n8b'; Stop-Process $full -Force; Start-Sleep 1; Cmd 'do=stop'
# ---- Auto-hide ----
MouseTo 960 300; [W]::AutoHide($true); Start-Sleep 3; for($i=60;$i -ge 0;$i-=4){ [W]::mouse_event(0x8001,9000,[int](65535*($SH-1-$i)/$SH),0,[IntPtr]::Zero); Start-Sleep -Milliseconds 25 }; Start-Sleep 1; Counter $true; Start-Sleep 1; Corner 'p8-autohide'; $r=Rect (Panel); Say "auto-hide panel $($r.l),$($r.t),$($r.r),$($r.b)"; Key 27; MouseTo 960 300; [W]::AutoHide($false); Start-Sleep 2
# ---- Light, and 150% ----
Theme 1; Back 'wall'; Cmd 'do=click ends=700'; Counter $true; Corner 'p9-light'; Key 27; Theme 0
Say "dpi $([W]::Dpi(2))"; Start-Sleep 4; $script:Z=1.5; Counter $true; Start-Sleep -Milliseconds 500; Corner 'p10-150'; Key 27; Cmd 'ends=1'; Start-Sleep 2; Notice 'n9-150'; [W]::Dpi(0)|Out-Null; $script:Z=1.0; Start-Sleep 2
Stop-Process $p -Force; Remove-Item Env:LITETRAY_DEMO; Say "scenes took $($w.Elapsed.TotalSeconds) s"
Copy-Item "$d\log.txt" "$out\app-log.txt" -EA SilentlyContinue
if(Test-Path "$d\crash.txt"){ Say 'CRASH'; $log+=(Get-Content "$d\crash.txt" -TotalCount 30) }
$log | Set-Content "$out\log.txt" -Encoding utf8
exit 0
