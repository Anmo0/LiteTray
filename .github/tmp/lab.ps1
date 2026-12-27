param([string]$Exe, [string]$Name, [string]$Conf="owner", [int]$Settle=70, [int]$Window=60, [switch]$Open, [switch]$Map)
# One run of LiteTray in the owner's kind of setup, measured from outside.
$ErrorActionPreference='Continue'
$fp = "$PWD\bin\footprint.exe"
$app = "$env:RUNNER_TEMP\app-$Name"; New-Item -ItemType Directory -Force "$app\LiteTray" | Out-Null
$owner = @"
[general]
first_run_done = true
layout_fix = true
keep_translucenttb = true
keep_wallpaper = true
sonar = true
voicemeeter = true
obs_sync = true
language = ar
prayer = true
prayer_city = Riyadh
prayer_lang = ar
check_updates = false
sonar_keep = true
sonar_outputs = Headphones (2- Arctis Nova 7) | VG27AQ3A (NVIDIA High Definition Audio) | Speakers (Steam Streaming Speakers)
sonar_outputs_excluded = Headphones (GAMING DONGLE) | Realtek Digital Output (2- Realtek(R) Audio) | Speakers (VB-Audio Voicemeeter VAIO)
sonar_mics = Microphone (HyperX Quadcast)
pomodoro = true
mouse_on_card = true
notice_style = glass
"@
$plain = "[general]`nfirst_run_done = true`ncheck_updates = false`n"
[IO.File]::WriteAllText("$app\LiteTray\settings.ini", $(if ($Conf -eq 'owner') { $owner } else { $plain }))
$env:APPDATA = $app
Add-Type -Namespace L -Name U -MemberDefinition '[DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string c,string t);[DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h,uint m,IntPtr w,IntPtr l);' -ErrorAction SilentlyContinue
"=== $Name ($Conf)"
$p = Start-Process $Exe -PassThru
Start-Sleep 5
& $fp $p.Id 0.2 | Select-Object -First 1 | ForEach-Object { "  after 5 s: $_" }
Start-Sleep $Settle
if ($Map) { & $fp $p.Id $Window --map } else { & $fp $p.Id $Window }
if ($Open) {
  $h = [L.U]::FindWindow('LiteTrayMsg', $null)
  [void][L.U]::PostMessage($h, 0x8002, [IntPtr]::Zero, [IntPtr]::Zero)
  Start-Sleep 4
  & $fp $p.Id 2 | Select-Object -First 1 | ForEach-Object { "  menu open: $_" }
  [void][L.U]::PostMessage($h, 0x8002, [IntPtr]::Zero, [IntPtr]::Zero)
  Start-Sleep 30
  & $fp $p.Id 5 | Select-Object -First 1 | ForEach-Object { "  30 s after menu: $_" }
}
if ($p.HasExited) { "  EXITED $($p.ExitCode)"; Get-Content "$app\LiteTray\crash.txt" -ErrorAction SilentlyContinue }
Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
Start-Sleep 1
