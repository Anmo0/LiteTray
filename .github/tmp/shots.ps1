$ErrorActionPreference='Continue'
Add-Type -AssemblyName System.Windows.Forms,System.Drawing
Add-Type @"
using System;using System.Runtime.InteropServices;
public class W{[DllImport("user32.dll",CharSet=CharSet.Unicode)]public static extern bool SystemParametersInfo(int a,int b,string c,int d);}
"@
$out="$env:GITHUB_WORKSPACE\shots"; mkdir $out -Force | Out-Null
"$([Environment]::OSVersion.Version) $((Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion').CurrentBuildNumber)" | Tee-Object "$out\log.txt"
$b=[System.Windows.Forms.Screen]::PrimaryScreen.Bounds; "$b" | Tee-Object "$out\log.txt" -Append
$bmp=New-Object Drawing.Bitmap $b.Width,$b.Height; $g=[Drawing.Graphics]::FromImage($bmp)
$br=New-Object Drawing.Drawing2D.LinearGradientBrush $b,([Drawing.Color]::FromArgb(90,50,150)),([Drawing.Color]::FromArgb(255,150,90)),60
$g.FillRectangle($br,$b); $g.FillEllipse([Drawing.Brushes]::White,$b.Width/2,$b.Height-260,200,200); $bmp.Save("$env:TEMP\w.bmp",'Bmp')
[W]::SystemParametersInfo(20,0,"$env:TEMP\w.bmp",3) | Out-Null
Set-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize AppsUseLightTheme 0 -Type DWord -Force
Set-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize EnableTransparency 1 -Type DWord -Force
Get-Process | ? {$_.MainWindowTitle -and $_.ProcessName -ne 'explorer'} | % { "win: $($_.ProcessName) $($_.MainWindowTitle)" } | Tee-Object "$out\log.txt" -Append
(New-Object -ComObject Shell.Application).MinimizeAll()
function Shot($n){ $s=New-Object Drawing.Bitmap $b.Width,$b.Height; $q=[Drawing.Graphics]::FromImage($s); $q.CopyFromScreen($b.Location,[Drawing.Point]::Empty,$b.Size); $s.Save("$out\$n.png",'Png') }
Start-Sleep 2; Shot 'desktop'
$t=@('Sonar → Arctis Nova 7','Microphone muted','انتهى وقت التركيز: استرح 5 دقائق','Ctrl+Alt+A is used by another app. Close it and LiteTray takes over.')
for($i=0;$i -lt 5;$i++){ $p=Start-Process target\release\examples\osd_preview.exe -ArgumentList (@("$i")+($t|%{'"'+$_+'"'})) -PassThru -WindowStyle Hidden -RedirectStandardError "$out\osd$i.txt"
 Start-Sleep -Milliseconds 1200; for($k=0;$k -lt 4;$k++){ Shot "notice$i-$k"; Start-Sleep -Milliseconds 1650 }; $p.WaitForExit(5000)|Out-Null }
$d="$env:APPDATA\LiteTray"; mkdir $d -Force|Out-Null
$names='classic','live','board','pictures'
for($i=0;$i -lt 4;$i++){ Set-Content "$d\settings.ini" "[general]`nfirst_run_done = false`nsettings_style = $($names[$i])`npomodoro = true`n" -Encoding utf8
 $p=Start-Process target\release\litetray.exe -PassThru; Start-Sleep 7; Get-Process SystemSettings -EA SilentlyContinue | Stop-Process -Force; Start-Sleep 2; Shot "settings$i"
 $p.Refresh(); "style $($names[$i]): exited=$($p.HasExited) ws=$([math]::Round($p.WorkingSet64/1MB,1)) private=$([math]::Round($p.PrivateMemorySize64/1MB,1)) cpu=$($p.TotalProcessorTime.TotalMilliseconds)ms" | Tee-Object "$out\log.txt" -Append
 Stop-Process $p -Force -EA SilentlyContinue; Start-Sleep 1; Get-Content "$d\settings.ini" | Select-String 'style|notice' | Out-File "$out\log.txt" -Append }
if(Test-Path "$d\crash.txt"){ Copy-Item "$d\crash.txt" $out }
exit 0
