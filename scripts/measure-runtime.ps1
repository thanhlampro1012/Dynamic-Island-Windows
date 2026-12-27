[CmdletBinding()]
param(
    [Parameter(Mandatory)][int]$AppProcessId,
    [Parameter(Mandatory)][string]$CsvPath,
    [ValidateRange(1, 1440)][int]$Minutes = 480,
    [ValidateRange(1, 300)][int]$IntervalSeconds = 60
)

# Only process counters and visibility. Never read window titles or notifications.
$ErrorActionPreference = 'Stop'
if (Test-Path -LiteralPath $CsvPath) { throw 'Use a new CSV path for each run.' }
$app = Get-Process -Id $AppProcessId
if ($app.ProcessName -ne 'dynamic-rust') { throw 'Expected dynamic-rust.exe.' }
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class IslandSample {
    [DllImport("user32.dll", CharSet=CharSet.Unicode)]
    public static extern IntPtr FindWindowW(string cls, string name);
    [DllImport("user32.dll")]
    public static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
    [DllImport("user32.dll")]
    public static extern bool IsWindowVisible(IntPtr hwnd);
}
'@
$timer = [Diagnostics.Stopwatch]::StartNew()
$deadline = [TimeSpan]::FromMinutes($Minutes)
$previousSeconds = 0.0
$previousCpu = $null
while (-not $app.HasExited) {
    $app.Refresh()
    $window = [IslandSample]::FindWindowW('DynamicRustNativeIsland','Rustamic')
    [uint32]$owner = 0
    [void][IslandSample]::GetWindowThreadProcessId($window,[ref]$owner)
    $visible = if ($owner -eq $AppProcessId) { [IslandSample]::IsWindowVisible($window) }
    $now = $timer.Elapsed.TotalSeconds
    $cpu = $app.CPU
    $percent = if ($null -ne $previousCpu -and $now -gt $previousSeconds) {
        [math]::Round(100 * ($cpu - $previousCpu) / (($now - $previousSeconds) * [Environment]::ProcessorCount), 3)
    }
    [pscustomobject]@{
        TimeUtc = [DateTime]::UtcNow.ToString('o')
        ElapsedSeconds = [math]::Round($now)
        ProcessId = $AppProcessId
        Visible = $visible
        WorkingSetMiB = [math]::Round($app.WorkingSet64 / 1MB, 2)
        PrivateMiB = [math]::Round($app.PrivateMemorySize64 / 1MB, 2)
        CpuPercent = $percent
        Handles = $app.HandleCount
        Threads = $app.Threads.Count
        Responding = $app.Responding
    } | Export-Csv -LiteralPath $CsvPath -Append -NoTypeInformation -Encoding UTF8
    $previousCpu = $cpu
    $previousSeconds = $now
    $left = ($deadline - $timer.Elapsed).TotalMilliseconds
    if ($left -le 0 -or $app.WaitForExit([int][math]::Min($IntervalSeconds * 1000.0, [math]::Ceiling($left)))) { break }
}
