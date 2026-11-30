# Starts an exe, lets it settle, then samples memory and CPU over a window.
# PrivateWS = Task Manager's "Memory" column (PROCESS_MEMORY_COUNTERS_EX2.PrivateWorkingSetSize).
param(
    [Parameter(Mandatory)] [string] $Exe,
    [string] $Arg = "",
    [int] $Settle = 10,
    [int] $Window = 30,
    [int] $AttachPid = 0
)
if (-not ([System.Management.Automation.PSTypeName]'PsApiEx2').Type) {
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class PsApiEx2 {
  [StructLayout(LayoutKind.Sequential)] public struct PMC2 {
    public uint cb; public uint PageFaultCount; public UIntPtr PeakWorkingSetSize; public UIntPtr WorkingSetSize;
    public UIntPtr QuotaPeakPagedPoolUsage; public UIntPtr QuotaPagedPoolUsage; public UIntPtr QuotaPeakNonPagedPoolUsage;
    public UIntPtr QuotaNonPagedPoolUsage; public UIntPtr PagefileUsage; public UIntPtr PeakPagefileUsage;
    public UIntPtr PrivateUsage; public UIntPtr PrivateWorkingSetSize; public ulong SharedCommitUsage; }
  [DllImport("psapi.dll")] static extern bool GetProcessMemoryInfo(IntPtr h, out PMC2 c, uint cb);
  public static PMC2 Get(IntPtr h) { PMC2 c; GetProcessMemoryInfo(h, out c, (uint)Marshal.SizeOf(typeof(PMC2))); return c; }
}
"@
}
$p = if ($AttachPid) { Get-Process -Id $AttachPid } elseif ($Arg) { Start-Process $Exe -ArgumentList $Arg -PassThru } else { Start-Process $Exe -PassThru }
Start-Sleep -Seconds $Settle
$p.Refresh()
$cpu0 = $p.TotalProcessorTime
$t0 = Get-Date
Start-Sleep -Seconds $Window
$p.Refresh()
$cpuMs = ($p.TotalProcessorTime - $cpu0).TotalMilliseconds
$wall = ((Get-Date) - $t0).TotalMilliseconds
$c = [PsApiEx2]::Get($p.Handle)
[pscustomobject]@{
    Exe             = Split-Path $p.Path -Leaf
    Arg             = $Arg
    PrivateWS_MB    = [math]::Round($c.PrivateWorkingSetSize.ToUInt64() / 1MB, 2)
    WorkingSet_MB   = [math]::Round($c.WorkingSetSize.ToUInt64() / 1MB, 2)
    Commit_MB       = [math]::Round($c.PrivateUsage.ToUInt64() / 1MB, 2)
    CPU_ms          = [math]::Round($cpuMs, 1)
    CPU_pct         = [math]::Round(100 * $cpuMs / $wall / [Environment]::ProcessorCount, 3)
    Threads         = $p.Threads.Count
}
if (-not $AttachPid) { Stop-Process -Id $p.Id -Force }
