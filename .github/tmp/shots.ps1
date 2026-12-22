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
 public static string Modes(){var s="";var m=new DM();m.sz=(ushort)Marshal.SizeOf(typeof(DM));for(int i=0;EnumDisplaySettingsW(null,i,ref m);i++)s+=m.w+"x"+m.h+" ";return s;}
 public static int Mode(uint w,uint h){var m=new DM();m.sz=(ushort)Marshal.SizeOf(typeof(DM));for(int i=0;EnumDisplaySettingsW(null,i,ref m);i++)if(m.w==w&&m.h==h)return ChangeDisplaySettingsW(ref m,0);return -99;}
 public static int Dpi(int rel){uint a,b;GetDisplayConfigBufferSizes(2,out a,out b);var p=new byte[72*a];var q=new byte[64*b];int e=QueryDisplayConfig(2,ref a,p,ref b,q,IntPtr.Zero);if(e!=0)return 1000+e;var k=new byte[24];BitConverter.GetBytes(-4).CopyTo(k,0);BitConverter.GetBytes(24).CopyTo(k,4);Array.Copy(p,0,k,8,12);BitConverter.GetBytes(rel).CopyTo(k,20);return DisplayConfigSetDeviceInfo(k);}
 public static void Theme(){IntPtr r;SendMessageTimeoutW((IntPtr)0xffff,0x1A,IntPtr.Zero,"ImmersiveColorSet",2,2000,out r);}
 public static void AutoHide(bool on){var d=new ABD();d.cb=Marshal.SizeOf(typeof(ABD));d.h=FindWindow("Shell_TrayWnd",null);d.l=(IntPtr)(on?1:2);SHAppBarMessage(10,ref d);}
}
"@
[W]::SetProcessDpiAwarenessContext([IntPtr](-4))|Out-Null
$out="$PWD\shots"; mkdir $out -Force|Out-Null; $script:log=@(); $t="$PWD\.github\tmp"; $demo="$PWD\demo"; mkdir $demo -Force|Out-Null
$log+="modes: "+((([W]::Modes()) -split ' ' | Select-Object -Unique) -join ' ')
$r=[W]::Mode(2560,1440); $log+="2560x1440: $r"; if($r -ne 0){ $log+="1920x1080: $([W]::Mode(1920,1080))"; try{ Set-DisplayResolution -Width 1920 -Height 1080 -Force }catch{} }
Start-Sleep 3
function Size { $m=New-Object DM; $m.sz=[Runtime.InteropServices.Marshal]::SizeOf([type][DM]); [W]::EnumDisplaySettingsW([NullString]::Value,-1,[ref]$m)|Out-Null; return $m.w,$m.h }
$SW,$SH=Size; $log+="screen $SW x $SH"
function Shot($n,$x=0,$y=0,$w=$SW,$h=$SH){ $s=New-Object Drawing.Bitmap ([int]$w),([int]$h); $g=[Drawing.Graphics]::FromImage($s); $g.CopyFromScreen([int]$x,[int]$y,0,0,$s.Size); $s.Save("$out\$n.png",'Png'); $g.Dispose(); $s.Dispose() }
$pk='HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'
function Theme($apps,$sys){ Set-ItemProperty $pk AppsUseLightTheme $apps -Type DWord -Force; Set-ItemProperty $pk SystemUsesLightTheme $sys -Type DWord -Force; [W]::Theme(); Start-Sleep -Milliseconds 900 }
$d="$env:APPDATA\LiteTray"; mkdir $d -Force|Out-Null; $env:LITETRAY_LOG='1'
$env:LITETRAY_PIDS=((Get-Process explorer,msedge,powershell,ServerManager,cmd,conhost,WindowsTerminal -EA SilentlyContinue | Select-Object -First 5).Id -join ',')
(New-Object -ComObject Shell.Application).MinimizeAll()
$script:back=$null
function Back($n){ if($script:back){ Stop-Process $script:back -Force -EA SilentlyContinue }; $script:back=Start-Process powershell -ArgumentList '-WindowStyle','Hidden','-ExecutionPolicy','Bypass','-File',"$t\back.ps1","$t\$n.png" -PassThru; Start-Sleep -Milliseconds 2500 }
function Cmd($c){ Remove-Item "$demo\done.txt" -EA SilentlyContinue; Set-Content "$demo\cmd.tmp" $c -Encoding ascii; Move-Item "$demo\cmd.tmp" "$demo\cmd.txt" -Force; for($i=0;$i -lt 40 -and !(Test-Path "$demo\done.txt");$i++){ Start-Sleep -Milliseconds 50 }; Start-Sleep -Milliseconds 450 }
function Ini($s='live'){ Set-Content "$d\settings.ini" "[general]`nfirst_run_done = true`nprayer = true`nprayer_city = Riyadh`nprayer_lang = ar`npomodoro = true`nsettings_style = $s`n" -Encoding ascii }
function Hwnd { [W]::FindWindow([NullString]::Value,'LiteTray Settings') }
function Put($h,$w,$hh){ [W]::ShowWindow($h,9)|Out-Null; $x=[math]::Max(20,($SW-$w)/2); $y=[math]::Max(10,($SH-60-$hh)/2); [W]::SetWindowPos($h,[IntPtr]::Zero,$x,$y,$w,$hh,4)|Out-Null; Start-Sleep -Milliseconds 700 }
function Win($n,$h){ $r=New-Object R; [W]::GetWindowRect($h,[ref]$r)|Out-Null; $l=[math]::Max(0,$r.l+7); $tt=[math]::Max(0,$r.t); Shot $n $l $tt ([math]::Min($SW,$r.r-7)-$l) ([math]::Min($SH,$r.b-7)-$tt) }
function Strip($n){ $b=[W]::FindWindow('Shell_TrayWnd',[NullString]::Value); $r=New-Object R; [W]::GetWindowRect($b,[ref]$r)|Out-Null; Shot $n 0 $r.t ([math]::Min(700,$SW)) ($r.b-$r.t) }
function Print($n,$h){ Cmd "snap=$n"; Start-Sleep -Milliseconds 600; $b=[IO.File]::ReadAllBytes("$demo\$n.ppm"); $e=[Array]::IndexOf($b,[byte]10); $d=[Text.Encoding]::ASCII.GetString($b,0,$e).Split(' '); $w=[int]$d[1]; $hh=[int]$d[2]; [Pic]::Save($b,$e+1,$w,$hh,"$out\$n.png"); $script:log+="snap ${n}: $w x $hh" }
Add-Type -ReferencedAssemblies System.Drawing @"
public class Pic{public static void Save(byte[] b,int o,int w,int h,string f){var s=new System.Drawing.Bitmap(w,h,System.Drawing.Imaging.PixelFormat.Format24bppRgb);var d=s.LockBits(new System.Drawing.Rectangle(0,0,w,h),System.Drawing.Imaging.ImageLockMode.WriteOnly,s.PixelFormat);var r=new byte[d.Stride];for(int y=0;y<h;y++){for(int x=0;x<w;x++){int i=o+3*(y*w+x);r[3*x]=b[i+2];r[3*x+1]=b[i+1];r[3*x+2]=b[i];}System.Runtime.InteropServices.Marshal.Copy(r,0,(System.IntPtr)(d.Scan0.ToInt64()+(long)y*d.Stride),d.Stride);}s.UnlockBits(d);s.Save(f);}}
"@
$new='target\release\litetray.exe'
function Start-New { $env:LITETRAY_DEMO=$demo; $p=Start-Process $new -PassThru; Start-Sleep 4; for($i=0;$i -lt 30 -and (Hwnd) -eq [IntPtr]::Zero;$i++){ Start-Sleep -Milliseconds 200 }; Start-Sleep 1; [W]::SetForegroundWindow((Hwnd))|Out-Null; return $p }


# ---- By hand: real clicks and keys, then what LiteTray wrote down ----
Theme 0 0; Back 'code'
function Click($x,$y){ $r=New-Object R; [W]::GetWindowRect((Hwnd),[ref]$r)|Out-Null; [W]::SetCursorPos($r.l+7+$x,$r.t+$y)|Out-Null; Start-Sleep -Milliseconds 120; [W]::mouse_event(1,1,0,0,[IntPtr]::Zero); Start-Sleep -Milliseconds 60; [W]::mouse_event(2,0,0,0,[IntPtr]::Zero); Start-Sleep -Milliseconds 60; [W]::mouse_event(4,0,0,0,[IntPtr]::Zero); Start-Sleep -Milliseconds 700 }
function Drag($x,$y,$x2){ $r=New-Object R; [W]::GetWindowRect((Hwnd),[ref]$r)|Out-Null; [W]::SetCursorPos($r.l+7+$x,$r.t+$y)|Out-Null; Start-Sleep -Milliseconds 120; [W]::mouse_event(2,0,0,0,[IntPtr]::Zero); $n=12; for($i=1;$i -le $n;$i++){ [W]::SetCursorPos($r.l+7+$x+($x2-$x)*$i/$n,$r.t+$y)|Out-Null; [W]::mouse_event(1,0,0,0,[IntPtr]::Zero); Start-Sleep -Milliseconds 30 }; [W]::mouse_event(4,0,0,0,[IntPtr]::Zero); Start-Sleep -Milliseconds 600 }
function Keys($k){ [Windows.Forms.SendKeys]::SendWait($k); Start-Sleep -Milliseconds 500 }
function Said($n){ $t=(Get-Content "$d\settings.ini") -match '^(pomodoro|prayer|settings_style|counter|taskbar|layout|notice|prayer_style|battery_style)'; $script:log+="after ${n}: $($t -join '; ')" }
# Who had the dropped look: a real start, not the sample one.
Ini 'pictures'; (Get-Content "$d\settings.ini") -replace 'first_run_done = true','first_run_done = false' | Set-Content "$d\settings.ini"
$p=Start-Process $new -PassThru; Start-Sleep 5; Get-Process SystemSettings -EA SilentlyContinue | Stop-Process -Force; $h=Hwnd; [W]::SetForegroundWindow($h)|Out-Null; Start-Sleep 1; Put $h 956 699; Win 'gone-1-start' $h
Said 'start'; Click 100 648; Win 'gone-2-general' $h; Click 860 282; Keys '{DOWN}{ENTER}'; Said 'a change'; Win 'gone-3-changed' $h
$log+="alive: $(!$p.HasExited)"; Stop-Process $p -Force; Start-Sleep 1
Ini; $p=Start-New; $h=Hwnd
Put $h 956 699; Cmd 'look=0 page=1'; Win 'two-m-live-1' $h; Cmd 'page=0'; Win 'two-m-live-0' $h; Click 860 590; Win 'two-m-list' $h; Keys '{ESC}'; Cmd 'look=1 page=-1'; Win 'two-m-board' $h
[W]::ShowWindow($h,3)|Out-Null; Start-Sleep 2; Cmd 'look=0 page=0'; Shot 'two-max-general'; Cmd 'page=1'; Shot 'two-max-sound'; Cmd 'look=1 page=-1'; Shot 'two-max-board'; Cmd 'page=0'; Shot 'two-max-board-general'
# Picked with the mouse from the pictures, there and back.
Click 1700 330; Shot 'two-pick-board'; Cmd 'look=0 page=0'; Click 1300 330; Shot 'two-pick-live'
if(Test-Path "$d\crash.txt"){ $log+='CRASH'; $log+=(Get-Content "$d\crash.txt" -TotalCount 30) }
$log | Set-Content "$out\log.txt"
exit 0
