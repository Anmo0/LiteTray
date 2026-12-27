# The programs LiteTray looks for on the owner's PC, played by stand-ins.
net start audiosrv 2>&1 | Out-Null
$gg='C:\ProgramData\SteelSeries\GG'; New-Item -ItemType Directory -Force $gg | Out-Null
'{"address":"127.0.0.1:53597","encryptedAddress":"127.0.0.1:53597","ggEncryptedAddress":"127.0.0.1:53598"}' | Out-File -Encoding ascii "$gg\coreProps.json"
$t="$env:RUNNER_TEMP\cert"; New-Item -ItemType Directory -Force $t | Out-Null
& 'C:\Program Files\Git\usr\bin\openssl.exe' req -x509 -newkey rsa:2048 -nodes -keyout "$t\k.pem" -out "$t\c.pem" -days 2 -subj '/CN=localhost' 2>&1 | Out-Null
Start-Process python -ArgumentList '-I',"$PWD\.github\tmp\sonar.py",$t -WindowStyle Hidden
New-Item -ItemType Directory -Force "$env:LOCALAPPDATA\Packages\28017CharlesMilette.TranslucentTB_v826wp6bftszj" | Out-Null
$we="$env:RUNNER_TEMP\we"; New-Item -ItemType Directory -Force $we | Out-Null
Copy-Item bin\bare.exe "$we\translucenttb.exe"; Copy-Item bin\bare.exe "$we\wallpaper64.exe"
'{}' | Out-File -Encoding ascii "$we\config.json"
Start-Process "$we\translucenttb.exe" sleep; Start-Process "$we\wallpaper64.exe" sleep
Start-Sleep 3
(Invoke-WebRequest -UseBasicParsing http://127.0.0.1:53744/classicRedirections).Content.Length
Get-Process explorer,python,translucenttb,wallpaper64 -ErrorAction SilentlyContinue | Select-Object Name,Id | Out-String
(Get-CimInstance Win32_OperatingSystem).Caption; $env:NUMBER_OF_PROCESSORS
