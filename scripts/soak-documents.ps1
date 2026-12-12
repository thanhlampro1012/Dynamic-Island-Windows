# Requires a local Kensaku test index and PDF as in test-documents.ps1.
param(
    [Parameter(Mandatory)][string]$Cli,
    [Parameter(Mandatory)][string]$Index,
    [Parameter(Mandatory)][string]$SamplePdf,
    [ValidateRange(1,14400)][int]$Seconds = 7200,
    [string]$OutputDirectory = (Join-Path $PSScriptRoot '..\target\soak')
)
$ErrorActionPreference = 'Stop'
$original = $env:KENSAKU_CLI, $env:KENSAKU_DATA_DIR, $env:DOCUMENT_SEARCH_TEST_PDF, $env:ISLAND_SOAK_SECONDS
Push-Location (Split-Path $PSScriptRoot)
try {
    $env:KENSAKU_CLI = (Resolve-Path -LiteralPath $Cli).ProviderPath
    $env:KENSAKU_DATA_DIR = (Resolve-Path -LiteralPath $Index).ProviderPath
    $env:DOCUMENT_SEARCH_TEST_PDF = (Resolve-Path -LiteralPath $SamplePdf).ProviderPath
    $env:ISLAND_SOAK_SECONDS = "$Seconds"
    if ([IO.Path]::GetExtension($SamplePdf) -ne '.pdf') { throw 'Expected a test PDF.' }
    $build = cargo test --bin dynamic-rust --offline --release --no-run --locked --message-format=json
    if ($LASTEXITCODE) { throw 'Test build failed.' }
    $bins = @($build | ForEach-Object { ConvertFrom-Json -InputObject $_ } |
        Where-Object { $_.executable -and $_.profile.test -and $_.target.name -eq 'dynamic-rust' })
    if ($bins.Count -ne 1) { throw 'Expected exactly one Island test executable.' }
    $dir = (New-Item -ItemType Directory -Path (Join-Path $OutputDirectory (Get-Date -Format 'yyyyMMdd-HHmmss'))).FullName
    $stdout = Join-Path $dir 'stdout.log'
    $stderr = Join-Path $dir 'stderr.log'
    $csv = Join-Path $dir 'samples.csv'
    $status = Join-Path $dir 'status.txt'
    $case = 'documents::tests::rapid_filter_changes_return_the_latest_pdf'
    $timer = [Diagnostics.Stopwatch]::StartNew()
    $job = Start-Process -FilePath $bins[0].executable -ArgumentList '--ignored','--exact','--nocapture',$case -WindowStyle Hidden -RedirectStandardOutput $stdout -RedirectStandardError $stderr -PassThru
    # Keep the native handle open so Windows PowerShell can read ExitCode after exit.
    $null = $job.Handle
    Write-Output $dir
    "RUNNING pid=$($job.Id) duration=$Seconds" | Set-Content -LiteralPath $status -Encoding UTF8
    do {
        $apps = @(Get-Process -Name dynamic-rust,PieWheel,kensaku -ErrorAction SilentlyContinue)
        $children = @(Get-CimInstance Win32_Process -Filter "ParentProcessId=$($job.Id) AND Name='kensaku-cli.exe'")
        foreach ($child in $children) {
            $apps += @(Get-Process -Id $child.ProcessId -ErrorAction SilentlyContinue)
        }
        $job.Refresh()
        foreach ($app in @($job) + $apps) {
            if ($app.HasExited) { continue }
            [pscustomobject]@{
                elapsed_s = [int]$timer.Elapsed.TotalSeconds
                timestamp = (Get-Date -Format o)
                app = if ($app.Id -eq $job.Id) { 'worker' } else { $app.ProcessName }
                pid = $app.Id
                cpu_seconds = [math]::Round($app.CPU,3)
                private_bytes = $app.PrivateMemorySize64
                working_set_bytes = $app.WorkingSet64
                handles = $app.HandleCount
            } | Export-Csv -LiteralPath $csv -NoTypeInformation -Append -Encoding UTF8
        }
    } until ($job.WaitForExit([Math]::Min(30000, $Seconds * 1000)))
    $job.WaitForExit()
    $result = Get-Content -LiteralPath $stdout -Raw
    if ($job.ExitCode -ne 0 -or $result -notmatch 'test result: ok\. 1 passed;' -or $timer.Elapsed.TotalSeconds -lt $Seconds) {
        throw "Soak failed or stopped early (exit=$($job.ExitCode), elapsed=$($timer.Elapsed.TotalSeconds)). Check stderr.log."
    }
    "PASS duration=$([int]$timer.Elapsed.TotalSeconds)" | Set-Content -LiteralPath $status -Encoding UTF8
    Get-Content -LiteralPath $stderr -Encoding UTF8 | Add-Content -LiteralPath $status -Encoding UTF8
    Get-Content -LiteralPath $status -Encoding UTF8
} catch {
    if ($status) { "FAIL $_" | Set-Content -LiteralPath $status }
    throw
} finally {
    $env:KENSAKU_CLI, $env:KENSAKU_DATA_DIR, $env:DOCUMENT_SEARCH_TEST_PDF, $env:ISLAND_SOAK_SECONDS = $original
    Pop-Location
}
