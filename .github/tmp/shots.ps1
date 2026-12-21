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
# What the pictures show, as text: how the screen differs from the bare desktop.
$desk=New-Object Drawing.Bitmap "$out\desktop.png"
function Hex($c){ '{0:x2}{1:x2}{2:x2}' -f $c.R,$c.G,$c.B }
function Tell($n){ $i=New-Object Drawing.Bitmap "$out\$n.png"; $x0=99999;$y0=99999;$x1=-1;$y1=-1;$c=0; $set=@{}
 for($y=0;$y -lt $b.Height-48;$y+=4){ for($x=0;$x -lt $b.Width;$x+=4){ $p=$i.GetPixel($x,$y);$q=$desk.GetPixel($x,$y)
  if([math]::Abs($p.R-$q.R)+[math]::Abs($p.G-$q.G)+[math]::Abs($p.B-$q.B) -gt 60){ $c++; if($x -lt $x0){$x0=$x}; if($x -gt $x1){$x1=$x}; if($y -lt $y0){$y0=$y}; if($y -gt $y1){$y1=$y}; $set["$($p.R -shr 4),$($p.G -shr 4),$($p.B -shr 4)"]=1 } } }
 $m=''; if($c){ $ym=[int](($y0+$y1)/2); foreach($f in 0.02,0.06,0.3,0.6,0.9,0.98){ $m+=(Hex $i.GetPixel([int]($x0+($x1-$x0)*$f),$ym))+' ' } }
 "$n changed=$c box=$x0,$y0-$x1,$y1 colours=$($set.Count) row=$m" }
$r=@(Get-Content "$out\log.txt")
foreach($i in 0..4){ foreach($k in 0..3){ $r+=Tell "notice$i-$k" } }
foreach($i in 0..3){ $r+=Tell "settings$i" }
if(Test-Path "$d\crash.txt"){ $r+='CRASH '+((Get-Content "$d\crash.txt" -TotalCount 12) -join ' | ') }
foreach($i in 0..4){ $r+=(Get-Content "$out\osd$i.txt" -EA SilentlyContinue | Select-Object -First 3) }
$t=($r | ? {$_} ) ; for($i=0;$i -lt $t.Count;$i+=9){ "::notice title=shots$i::" + (($t[$i..([math]::Min($i+8,$t.Count-1))]) -join '%0A') }
exit 0
