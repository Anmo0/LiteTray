$ErrorActionPreference='Continue'
Add-Type -AssemblyName System.Windows.Forms,System.Drawing
Add-Type -ReferencedAssemblies System.Drawing @"
using System;using System.Runtime.InteropServices;
public struct R{public int l,t,r,b;}
[StructLayout(LayoutKind.Sequential,CharSet=CharSet.Unicode)] public struct DM{[MarshalAs(UnmanagedType.ByValTStr,SizeConst=32)]public string n;public ushort sv,dv,sz,dx;public uint f;public int x,y;public uint o,fo;public short c,du,yr,tt,co;[MarshalAs(UnmanagedType.ByValTStr,SizeConst=32)]public string fn;public ushort lp;public uint bpp,w,h,fl,hz,a,b,cc,d,e,g,i,j;}
[StructLayout(LayoutKind.Sequential)] public struct ABD{public int cb;public IntPtr h;public uint m,e;public R r;public IntPtr l;}
public class W{
 [DllImport("user32.dll",CharSet=CharSet.Unicode)]public static extern int GetClassNameW(IntPtr h,System.Text.StringBuilder s,int n);
 [DllImport("user32.dll")]public static extern bool PostMessageW(IntPtr h,uint m,IntPtr w,IntPtr l);
 [DllImport("dwmapi.dll")]public static extern int DwmGetWindowAttribute(IntPtr h,int a,out int v,int n);
 [DllImport("user32.dll")]public static extern IntPtr GetForegroundWindow();
 public static IntPtr Menu(){IntPtr h=IntPtr.Zero;while((h=FindWindowEx(IntPtr.Zero,h,null,"LiteTray"))!=IntPtr.Zero){var s=new System.Text.StringBuilder(99);GetClassNameW(h,s,99);if(s.ToString()!="LiteTrayMsg")return h;}return h;}
 public static bool Shown(){IntPtr h=Menu();int c;R r;if(h==IntPtr.Zero||!IsWindowVisible(h))return false;DwmGetWindowAttribute(h,14,out c,4);GetWindowRect(h,out r);return c==0&&r.l>-30000&&r.t>-30000;}
 public static void Ask(){PostMessageW(FindWindow("LiteTrayMsg",null),0x8002,IntPtr.Zero,IntPtr.Zero);}
 static int[] Px(System.Drawing.Bitmap b,System.Drawing.Graphics g,int x,int y){g.CopyFromScreen(x,y,0,0,b.Size);var o=new int[120];for(int i=0;i<120;i++)o[i]=b.GetPixel(i%6*9,i/6*14).ToArgb();return o;}
 // Milliseconds until the window is there, and until what is on the screen has changed.
 public static double[] Open(int x,int y){var b=new System.Drawing.Bitmap(60,300);var g=System.Drawing.Graphics.FromImage(b);var old=Px(b,g,x,y);var t=System.Diagnostics.Stopwatch.StartNew();Ask();double a=-1;while(t.ElapsedMilliseconds<3000){if(a<0){if(Shown())a=t.Elapsed.TotalMilliseconds;else System.Threading.Thread.Sleep(1);}else{int n=0;var now=Px(b,g,x,y);for(int i=0;i<120;i++)if(now[i]!=old[i])n++;if(n>70)return new[]{a,t.Elapsed.TotalMilliseconds};}}return new[]{a,-1};}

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
 public static string Modes(){var s="";var m=new DM();m.sz=(ushort)Marshal.SizeOf(typeof(DM));for(int i=0;EnumDisplaySettingsW(null,i,ref m);i++)s+=m.w+"x"+m.h+" ";return s;}
 public static int Mode(uint w,uint h){var m=new DM();m.sz=(ushort)Marshal.SizeOf(typeof(DM));for(int i=0;EnumDisplaySettingsW(null,i,ref m);i++)if(m.w==w&&m.h==h)return ChangeDisplaySettingsW(ref m,0);return -99;}
 public static int Dpi(int rel){uint a,b;GetDisplayConfigBufferSizes(2,out a,out b);var p=new byte[72*a];var q=new byte[64*b];int e=QueryDisplayConfig(2,ref a,p,ref b,q,IntPtr.Zero);if(e!=0)return 1000+e;var k=new byte[24];BitConverter.GetBytes(-4).CopyTo(k,0);BitConverter.GetBytes(24).CopyTo(k,4);Array.Copy(p,0,k,8,12);BitConverter.GetBytes(rel).CopyTo(k,20);return DisplayConfigSetDeviceInfo(k);}
 public static void Theme(){IntPtr r;SendMessageTimeoutW((IntPtr)0xffff,0x1A,IntPtr.Zero,"ImmersiveColorSet",2,2000,out r);}
 public static void AutoHide(bool on){var d=new ABD();d.cb=Marshal.SizeOf(typeof(ABD));d.h=FindWindow("Shell_TrayWnd",null);d.l=(IntPtr)(on?1:2);SHAppBarMessage(10,ref d);}
}
"@

[W]::SetProcessDpiAwarenessContext([IntPtr](-4))|Out-Null
$out="$PWD\shots"; mkdir $out -Force|Out-Null; $script:log=@(); $t="$PWD\.github\tmp"; $demo="$PWD\demo"; mkdir $demo -Force|Out-Null; Copy-Item "$t\icons" $demo -Recurse
$r=[W]::Mode(1920,1080); $log+="1920x1080: $r"; if($r -ne 0){ try{ Set-DisplayResolution -Width 1920 -Height 1080 -Force }catch{} }
Start-Sleep 3
function Size { $m=New-Object DM; $m.sz=[Runtime.InteropServices.Marshal]::SizeOf([type][DM]); [W]::EnumDisplaySettingsW([NullString]::Value,-1,[ref]$m)|Out-Null; return $m.w,$m.h }
$SW,$SH=Size; $log+="screen $SW x $SH, cores $env:NUMBER_OF_PROCESSORS"
function Shot($n,$x=0,$y=0,$w=$SW,$h=$SH){ $s=New-Object Drawing.Bitmap ([int]$w),([int]$h); $g=[Drawing.Graphics]::FromImage($s); $g.CopyFromScreen([int]$x,[int]$y,0,0,$s.Size); $s.Save("$out\$n.png",'Png'); $g.Dispose(); $s.Dispose() }
$pk='HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'
function Theme($a){ Set-ItemProperty $pk AppsUseLightTheme $a -Type DWord -Force; Set-ItemProperty $pk SystemUsesLightTheme $a -Type DWord -Force; [W]::Theme(); Start-Sleep -Milliseconds 900 }
$d="$env:APPDATA\LiteTray"; mkdir $d -Force|Out-Null; $env:LITETRAY_LOG='1'
Set-Content "$d\settings.ini" "[general]`nfirst_run_done = true`n" -Encoding ascii
(New-Object -ComObject Shell.Application).MinimizeAll()
$script:back=$null
function Back($n){ if($script:back){ Stop-Process $script:back -Force -EA SilentlyContinue }; $script:back=Start-Process powershell -ArgumentList '-WindowStyle','Hidden','-ExecutionPolicy','Bypass','-File',"$t\back.ps1","$t\$n.png" -PassThru; Start-Sleep -Milliseconds 2500 }
function Corner { [W]::SetCursorPos($SW-60,$SH-20)|Out-Null }
function Cmd($c){ Remove-Item "$demo\done.txt" -EA SilentlyContinue; Set-Content "$demo\cmd.tmp" $c -Encoding ascii; Move-Item "$demo\cmd.tmp" "$demo\cmd.txt" -Force; for($i=0;$i -lt 60 -and !(Test-Path "$demo\done.txt");$i++){ Start-Sleep -Milliseconds 50 }; Start-Sleep -Milliseconds 350 }
function Rect { $r=New-Object R; [W]::GetWindowRect([W]::Menu(),[ref]$r)|Out-Null; return $r }
function Open { Corner; Start-Sleep -Milliseconds 350; [W]::Ask(); for($i=0;$i -lt 40 -and ![W]::Shown();$i++){ Start-Sleep -Milliseconds 50 }; Start-Sleep -Milliseconds 500 }
function Shut { if([W]::Shown()){ [W]::Ask(); Start-Sleep -Milliseconds 500 } }
# The menu with a little of what's around it.
function Menu($n,$m=14){ $r=Rect; $script:log+="${n}: $($r.l),$($r.t) $($r.r-$r.l) x $($r.b-$r.t)"; $l=[math]::Max(0,$r.l-$m); $u=[math]::Max(0,$r.t-$m); Shot $n $l $u ([math]::Min($SW,$r.r+$m)-$l) ([math]::Min($SH,$r.b+$m)-$u) }
function One($n,$c){ Shut; Cmd $c; Open; Menu $n; Shut }
function Start-It($exe,$keep=$true){ $env:LITETRAY_DEMO=$demo; if($keep){ $env:LITETRAY_KEEP_FLYOUT='1' } else { Remove-Item env:LITETRAY_KEEP_FLYOUT -EA SilentlyContinue }; $p=Start-Process $exe -PassThru; Start-Sleep 4; return $p }
function Click($x,$y){ $r=Rect; [W]::SetCursorPos($r.l+$x*$script:k,$r.t+$y*$script:k)|Out-Null; Start-Sleep -Milliseconds 120; [W]::mouse_event(1,1,0,0,[IntPtr]::Zero); Start-Sleep -Milliseconds 60; [W]::mouse_event(2,0,0,0,[IntPtr]::Zero); Start-Sleep -Milliseconds 60; [W]::mouse_event(4,0,0,0,[IntPtr]::Zero); Start-Sleep -Milliseconds 600 }
function Drag($x,$y,$x2){ $r=Rect; [W]::SetCursorPos($r.l+$x*$script:k,$r.t+$y*$script:k)|Out-Null; Start-Sleep -Milliseconds 120; [W]::mouse_event(2,0,0,0,[IntPtr]::Zero); $n=12; for($i=1;$i -le $n;$i++){ [W]::SetCursorPos($r.l+($x+($x2-$x)*$i/$n)*$script:k,$r.t+$y*$script:k)|Out-Null; [W]::mouse_event(1,0,0,0,[IntPtr]::Zero); Start-Sleep -Milliseconds 30 }; [W]::mouse_event(4,0,0,0,[IntPtr]::Zero); Start-Sleep -Milliseconds 500 }
$k=1; $all='apps=12 setups=2 outs=4 mons=2 bats=2 apollo=1 awake=0 link=0 status=0'; $few='apps=2 setups=2 outs=0 mons=1 bats=0 apollo=0 awake=1 link=0 status=0'
$new='exe\new\litetray.exe'; $old='exe\old\litetray.exe'
# ---- Measure both, one after the other, with the same content ----
Theme 0; Back 'code'
function Mem($p){ $p.Refresh(); $w=(Get-CimInstance Win32_PerfFormattedData_PerfProc_Process -Filter "IDProcess=$($p.Id)" -EA SilentlyContinue).WorkingSetPrivate; return "private $([math]::Round($p.PrivateMemorySize64/1MB,1)) MB, private working set $([math]::Round($w/1MB,1)) MB" }
foreach($which in 'old','new'){
  $p=Start-It (Get-Variable $which -ValueOnly); Cmd $all; Start-Sleep 3
  $log+="${which} before the menu: $(Mem $p)"
  Corner; Start-Sleep 1; $c0=$p.TotalProcessorTime; $a=@(); $b=@()
  foreach($i in 1..15){ $o=[W]::Open($SW-300,$SH-450); if($i -eq 1){ $log+="${which} first opening: there $([math]::Round($o[0])) ms, drawn $([math]::Round($o[1])) ms" } else { $a+=$o[0]; $b+=$o[1] }; Start-Sleep -Milliseconds 350; [W]::Ask(); Start-Sleep -Milliseconds 500 }
  $p.Refresh(); $cpu=($p.TotalProcessorTime-$c0).TotalMilliseconds/15
  $a=$a|Sort-Object; $b=$b|Sort-Object; $log+="${which} next 14: there median $([math]::Round($a[7])) max $([math]::Round($a[13])) ms, drawn median $([math]::Round($b[7])) max $([math]::Round($b[13])) ms; cpu each open+close $([math]::Round($cpu)) ms"
  Open; Start-Sleep 1; $log+="${which} open: $(Mem $p)"; $p.Refresh(); $c1=$p.TotalProcessorTime; Start-Sleep 8; $p.Refresh(); $log+="${which} open and still, cpu in 8 s: $(($p.TotalProcessorTime-$c1).TotalMilliseconds) ms"; Shut
  Start-Sleep 2; $log+="${which} after 16 openings: $(Mem $p)"; Stop-Process $p -Force; Start-Sleep 1
}
# ---- Pictures ----
$p=Start-It $old; One 'old-dark-many' $all; Theme 1; Back 'wall'; One 'old-light-many' $all; One 'old-light-few' $few; Stop-Process $p -Force; Start-Sleep 1
$p=Start-It $new; One 'new-light-many' $all; One 'new-light-few' $few; One 'new-light-full' 'apps=12 setups=5 outs=4 mons=2 bats=4 apollo=1 status=1 awake=0'
Theme 0; One 'new-wall-dark' "$all link=1 awake=1"; Back 'code'; One 'new-dark-many' $all; One 'new-dark-few' $few
Cmd $all; Open; Shot 'new-dark-screen'
# By hand.
Click 100 380; Menu 'hand-1-list'; Drag 240 75 200; Menu 'hand-2-list-drag'; Click 24 31; Menu 'hand-3-back'; Drag 260 65 150; Menu 'hand-4-master'; Click 360 430; Menu 'hand-5-together'; Shut
Open; Click 90 32; Start-Sleep 2; Shot 'hand-6-settings'; $log+="menu gone after opening Settings: $(![W]::Shown())"; Stop-Process $p -Force; Start-Sleep 1
# Closes at a click elsewhere, by Esc.
$p=Start-It $new $false; Cmd $all; Open; $log+="open, in front: $([W]::GetForegroundWindow() -eq [W]::Menu())"; [Windows.Forms.SendKeys]::SendWait('{ESC}'); Start-Sleep -Milliseconds 400; $log+="gone after Esc: $(![W]::Shown())"
Open; [W]::SetCursorPos(300,300)|Out-Null; [W]::mouse_event(2,0,0,0,[IntPtr]::Zero); [W]::mouse_event(4,0,0,0,[IntPtr]::Zero); Start-Sleep -Milliseconds 500; $log+="gone after a click elsewhere: $(![W]::Shown())"; Stop-Process $p -Force; Start-Sleep 1
# 150 %
$log+="dpi 150: $([W]::Dpi(2))"; Start-Sleep 4; $k=1.5
$p=Start-It $new; One 'new-150-dark-many' $all; Open; Shot 'new-150-screen'; Click 100 340; Menu 'new-150-list'; Shut; Theme 1; Back 'wall'; One 'new-150-light-many' $all; One 'new-150-light-few' $few
$log+="dpi back while running: $([W]::Dpi(0))"; Start-Sleep 4; One 'new-after-dpi' $all; Stop-Process $p -Force
$log+=(Get-Content "$d\*.log","$d\log.txt" -EA SilentlyContinue | Select-String 'menu:' | Select-Object -Last 12)
if(Test-Path "$d\crash.txt"){ $log+='CRASH'; $log+=(Get-Content "$d\crash.txt" -TotalCount 30) }
$log | Set-Content "$out\log.txt"
exit 0
