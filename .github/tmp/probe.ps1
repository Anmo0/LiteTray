$ErrorActionPreference='Continue'
Add-Type -AssemblyName System.Windows.Forms,System.Drawing
Add-Type @"
using System;using System.Runtime.InteropServices;
public struct R{public int l,t,r,b;}
public class W{
 [DllImport("user32.dll",CharSet=CharSet.Unicode)]public static extern IntPtr FindWindow(string c,string t);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)]public static extern IntPtr FindWindowEx(IntPtr p,IntPtr a,string c,string t);
 [DllImport("user32.dll")]public static extern bool GetWindowRect(IntPtr h,out R r);
 [DllImport("user32.dll")]public static extern bool SetCursorPos(int x,int y);
 [DllImport("user32.dll")]public static extern void mouse_event(uint f,int x,int y,uint d,IntPtr e);
 [DllImport("shell32.dll")]public static extern int SHQueryUserNotificationState(out int s);
}
"@
$out="$PWD\shots"; mkdir $out -Force|Out-Null; $log=@()
function Shot($n){ $b=[Windows.Forms.Screen]::PrimaryScreen.Bounds; $s=New-Object Drawing.Bitmap $b.Width,$b.Height; $g=[Drawing.Graphics]::FromImage($s); $g.CopyFromScreen(0,0,0,0,$s.Size); $s.Save("$out\$n.png",'Png'); $g.Dispose(); $s.Dispose() }
function Q { $s=0; [W]::SHQueryUserNotificationState([ref]$s)|Out-Null; $s }
$log+=(Get-CimInstance Win32_OperatingSystem).Caption+' '+(Get-CimInstance Win32_OperatingSystem).Version
$log+='toasts enabled: '+(Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\PushNotifications' -EA SilentlyContinue).ToastEnabled
(New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 2
$log+='--- probe on the desktop'; $log+=(& target\debug\examples\notify_probe.exe 5 $out 2>&1 | ForEach-Object { "$_" }); $log+="exit $LASTEXITCODE"
# A borderless window over the whole screen, in front: what a full-screen game or video looks like to Windows.
$full=Start-Process powershell -ArgumentList '-WindowStyle','Hidden','-Command','Add-Type -AssemblyName System.Windows.Forms; $f=New-Object Windows.Forms.Form; $f.FormBorderStyle=0; $f.StartPosition=0; $f.Bounds=[Windows.Forms.Screen]::PrimaryScreen.Bounds; $f.BackColor=''DarkSlateGray''; $f.TopMost=$true; $f.Add_Shown({$f.Activate()}); [Windows.Forms.Application]::Run($f)' -PassThru
Start-Sleep 5; $b=[Windows.Forms.Screen]::PrimaryScreen.Bounds; [W]::SetCursorPos(500,300)|Out-Null; [W]::mouse_event(2,0,0,0,0); [W]::mouse_event(4,0,0,0,0); Start-Sleep 2
$log+="--- probe behind a full-screen window (state $(Q))"; mkdir "$out\full" -Force|Out-Null
$log+=(& target\debug\examples\notify_probe.exe 3 "$out\full" 2>&1 | ForEach-Object { "$_" }); Get-ChildItem "$out\full" | ForEach-Object { Move-Item $_.FullName "$out\full-$($_.Name)" }; Remove-Item "$out\full"
Stop-Process $full -Force; Start-Sleep 2
# The released app itself, with one-minute rounds.
$d="$env:APPDATA\LiteTray"; mkdir $d -Force|Out-Null; $env:LITETRAY_LOG='1'
Set-Content "$d\settings.ini" "[general]`nfirst_run_done = true`npomodoro = true`npomodoro_focus = 1`npomodoro_break = 1`ncheck_updates = false`nprayer = false`nprayer_lang = en`n" -Encoding ascii
$p=Start-Process 'rel\litetray.exe' -PassThru; Start-Sleep 6
$bar=[W]::FindWindow('Shell_TrayWnd',[NullString]::Value); $s=[W]::FindWindowEx($bar,[IntPtr]::Zero,'LiteTrayStrip',[NullString]::Value); $r=New-Object R; [W]::GetWindowRect($s,[ref]$r)|Out-Null; $log+="strip $s at $($r.l),$($r.t) - $($r.r),$($r.b)"
Shot 'app-0-ready'
$log+='notification settings:'; $log+=(Get-ChildItem 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Notifications\Settings' -EA SilentlyContinue | ForEach-Object { "$($_.PSChildName) $($_.Property -join ',') $(($_.GetValueNames() | ForEach-Object { $k=$_; "$k=" + (Get-ItemProperty $_.PSPath -EA SilentlyContinue).$k }) -join ' ')" })
[W]::SetCursorPos(($r.l+$r.r)/2,($r.t+$r.b)/2)|Out-Null; Start-Sleep -Milliseconds 300; [W]::mouse_event(2,0,0,0,0); [W]::mouse_event(4,0,0,0,0)
$t=[Diagnostics.Stopwatch]::StartNew(); Start-Sleep 2; Shot 'app-1-started'; [W]::SetCursorPos(500,300)|Out-Null
foreach($at in 57,62,65,120,122,125){ $w=$at*1000-$t.ElapsedMilliseconds; if($w -gt 0){ Start-Sleep -Milliseconds $w }; Shot ("app-t{0:000}" -f $at) }
Stop-Process $p -Force
Get-ChildItem $d | ForEach-Object { $log+="file $($_.Name) $($_.Length)" }
Get-ChildItem $d -Filter *.txt | ForEach-Object { $log+="== $($_.Name)"; $log+=(Get-Content $_.FullName -Tail 40) }
$log | Set-Content "$out\log.txt" -Encoding utf8; $log
exit 0
