# Copies the release build to a fixed path (the tray icon's "show in taskbar" choice is tied
# to the exe path) and restarts LiteTray from there. Run: cargo build --release; .\install.ps1
$dest = Join-Path $env:LOCALAPPDATA "Programs\LiteTray"
New-Item -ItemType Directory -Force $dest | Out-Null
Get-Process litetray -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep -Milliseconds 500
Copy-Item (Join-Path $PSScriptRoot "target\release\litetray.exe") $dest -Force
Start-Process (Join-Path $dest "litetray.exe")
"Installed to $dest"
