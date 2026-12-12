# Windows-only. Use an isolated Kensaku index with a PDF containing "cơ sở dữ liệu".
param(
    [string]$Cli = $env:KENSAKU_CLI,
    [string]$Index = $env:KENSAKU_DATA_DIR,
    [string]$SamplePdf = $env:DOCUMENT_SEARCH_TEST_PDF
)
$ErrorActionPreference = 'Stop'
function Resolve-LocalFixture([string]$Path, [string]$Type) {
    if (!$Path -or !(Test-Path -LiteralPath $Path -PathType $Type)) {
        throw "Missing test fixture ($Type). Set -Cli, -Index and -SamplePdf."
    }
    $full = (Resolve-Path -LiteralPath $Path).ProviderPath
    if ($full -notmatch '^[a-zA-Z]:\\' -or [IO.DriveInfo]::new($full.Substring(0,3)).DriveType -ne 'Fixed') {
        throw 'Use local test fixtures on a fixed drive.'
    }
    return $full
}
$previous = $env:KENSAKU_CLI, $env:KENSAKU_DATA_DIR, $env:DOCUMENT_SEARCH_TEST_PDF
Push-Location (Split-Path $PSScriptRoot)
try {
    $env:KENSAKU_CLI = Resolve-LocalFixture $Cli Leaf
    $env:KENSAKU_DATA_DIR = Resolve-LocalFixture $Index Container
    $env:DOCUMENT_SEARCH_TEST_PDF = Resolve-LocalFixture $SamplePdf Leaf
    if ([IO.Path]::GetExtension($env:DOCUMENT_SEARCH_TEST_PDF) -ne '.pdf') { throw 'Expected a sample PDF.' }
    $cases = @(
        'documents::tests::indexed_pdf_via_stdio'
        'documents::tests::rapid_filter_changes_return_the_latest_pdf'
        'document_preview::tests::renders_first_pdf_page'
        'system::document_drag_tests::local_pdf_cancel_then_copy'
    )
    $report = cargo test --locked --offline --quiet --bin dynamic-rust -- --ignored --exact --test-threads=1 --nocapture @cases
    $report | Write-Output
    if ($LASTEXITCODE -or !($report -match 'test result: ok. 4 passed;')) {
        throw 'One or more document regression tests failed or were missing.'
    }
} finally {
    $env:KENSAKU_CLI, $env:KENSAKU_DATA_DIR, $env:DOCUMENT_SEARCH_TEST_PDF = $previous
    Pop-Location
}
