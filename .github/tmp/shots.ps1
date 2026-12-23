param($scale=2,$variant='after',$exe='target\release\litetray.exe')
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
$out="$PWD\shots\$variant-$scale"; mkdir $out -Force|Out-Null; $script:log=@(); $t="$PWD\.github\tmp"; $demo="$PWD\demo"; mkdir $demo -Force|Out-Null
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

function Go($lang){ Ini $lang; $env:LITETRAY_DEMO=$demo; $p=Start-Process $exe -PassThru; for($i=0;$i -lt 60 -and (Win 'LiteTray Settings') -eq [IntPtr]::Zero;$i++){ Start-Sleep -Milliseconds 250 }; Start-Sleep 1; $p }
function Park { [W]::SetCursorPos(1910,300)|Out-Null }
$log+="fonts: "+(((New-Object Drawing.Text.InstalledFontCollection).Families|ForEach-Object Name|Where-Object{$_ -match 'Segoe|Amiri|Sakkal'}) -join ', ')

$log+="dpi: $([W]::Dpi([int]$scale))"; Start-Sleep 3; Theme 0; Back 'wall'; Park
function Note { foreach($c in 'LiteTrayNotice','LiteTrayOsd'){ $h=[W]::FindWindow($c,[NullString]::Value); if($h -ne [IntPtr]::Zero -and [W]::IsWindowVisible($h)){ return $h } }; [IntPtr]::Zero }
# Waits for a notice; returns ms until it showed, or -1.
function WaitNote($ms){ $w=[Diagnostics.Stopwatch]::StartNew(); while($w.ElapsedMilliseconds -lt $ms){ if((Note) -ne [IntPtr]::Zero){ return $w.ElapsedMilliseconds }; Start-Sleep -Milliseconds 15 }; -1 }
$eve=@('053257','121957','152357','174457','191457')
foreach($lang in 'en','ar'){
  $p=Go $lang; if($lang -eq 'en'){ $s=Win 'LiteTray Settings'; Cmd 'look=0 page=4'; Start-Sleep 1; Around 'settings-prayer' $s 20 }; Cmd 'close=1'; Park
  foreach($k in 0..4){ Cmd "style=$k"; Cmd "clock=$($eve[$k])"; $a=WaitNote 6000; $f=[W]::Front(); $w=[Diagnostics.Stopwatch]::StartNew(); Start-Sleep -Milliseconds 1200
    $r=Rect (Note); Shot "notice-$lang-$k" ([math]::Max(0,($r.l+$r.r)/2-520)) ([math]::Max(0,$r.t-60)) 1040 ([math]::Min($SH,$r.b+60)-[math]::Max(0,$r.t-60))
    while((Note) -ne [IntPtr]::Zero -and $w.ElapsedMilliseconds -lt 9000){ Start-Sleep -Milliseconds 15 }; $log+="$lang look ${k}: after $a ms, on screen $($w.ElapsedMilliseconds) ms, focus '$f' -> '$([W]::Front())'" }
  Theme 1; Cmd "style=1"; Cmd "clock=152357"; WaitNote 6000|Out-Null; Start-Sleep 1; $r=Rect (Note); Shot "notice-$lang-1-light" ($SW/2-520) ([math]::Max(0,$r.t-60)) 1040 300; Theme 0
  Stop-Process -Id $p.Id -Force; Start-Sleep 1
}
if($scale -eq 1){
  # Over a full-screen window that is on top of everything, as a borderless game is.
  $p=Go 'ar'; Cmd 'close=1'; Cmd 'style=0'
  $fs=Start-Process powershell -ArgumentList '-WindowStyle','Hidden','-Command',"Add-Type -AssemblyName System.Windows.Forms; `$f=New-Object Windows.Forms.Form; `$f.FormBorderStyle='None'; `$f.WindowState='Maximized'; `$f.TopMost=`$true; `$f.BackColor='DarkSlateBlue'; `$f.Text='game'; [Windows.Forms.Application]::Run(`$f)" -PassThru; Start-Sleep 4
  Cmd "clock=152357"; $a=WaitNote 6000; Start-Sleep 1; Shot 'fullscreen'; $log+="full screen: after $a ms, front '$([W]::Front())'"; Stop-Process -Id $fs.Id -Force; Start-Sleep 5
  # Once: the card open (a wake a second) through the whole minute and the next.
  Cmd "clock=174458"; Cmd "pcard=$((StripH).ToInt32())"; $n=0; $was=$false; $w=[Diagnostics.Stopwatch]::StartNew(); while($w.ElapsedMilliseconds -lt 100000){ $on=(Note) -ne [IntPtr]::Zero; if($on -and !$was){ $n++ }; $was=$on; Start-Sleep -Milliseconds 100 }; $log+="shown $n time(s) in 100 s with the card open"
  Stop-Process -Id $p.Id -Force; Start-Sleep 1
  # The real clock, no sample data.
  Remove-Item Env:LITETRAY_DEMO; Ini 'ar'; $p0=[DateTime]::UtcNow; $sw=[Diagnostics.Stopwatch]::StartNew(); $day=$p0.Date
  function Clock($h,$m,$s){ Set-Date ([DateTime]::SpecifyKind($day.AddHours($h).AddMinutes($m).AddSeconds($s),'Utc').ToLocalTime())|Out-Null }
  Stop-Service w32time,vmictimesync -Force -EA SilentlyContinue; $log+="time services: $((Get-Service w32time,vmictimesync -EA SilentlyContinue|ForEach-Object{"$($_.Name) $($_.Status)"}) -join ", ")"
  Clock 12 20 0; $p=Start-Process $exe -PassThru; Start-Sleep 8
  Clock 12 23 40; $a=WaitNote 90000; $log+="real clock: said after $a ms, at $([DateTime]::UtcNow.ToString('HH:mm:ss.fff')) UTC (Asr is 12:24 UTC)"; Start-Sleep 5
  Clock 12 23 50; $a=WaitNote 75000; $log+="clock set back over it: $a (-1 = not said again), now $([DateTime]::UtcNow.ToString('HH:mm:ss'))"
  Clock 14 45 20; $a=WaitNote 5000; $log+="clock jumps to 20 s after Maghrib: said after $a ms"; Start-Sleep 5
  Clock 16 25 0; $a=WaitNote 65000; $log+="clock jumps to 10 min after Isha: $a (-1 = nothing said late)"
  Set-Date ($p0.Add($sw.Elapsed).ToLocalTime())|Out-Null
  Stop-Process -Id $p.Id -Force; $log+=(Select-String -Path "$d\log.txt" -Pattern 'said at' | ForEach-Object Line)
}
if(Test-Path "$d\crash.txt"){ $log+='CRASH'; $log+=(Get-Content "$d\crash.txt" -TotalCount 30) }
$log | Set-Content "$out\log.txt" -Encoding utf8
exit 0
