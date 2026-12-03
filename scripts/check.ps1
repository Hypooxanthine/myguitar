# Runs every check: formatting, lints, tests and coverage (90% of lines minimum).
# Usage: powershell -File scripts/check.ps1

$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..")

# Hardware glue, not unit-testable: window startup and audio device setup.
$excluded = 'crates[\\/](app[\\/]src[\\/]main\.rs|audio[\\/]src[\\/]output\.rs)$'

$steps = @(
    @("fmt", "--all", "--check"),
    @("clippy", "--workspace", "--all-targets", "--", "-D", "warnings"),
    @("llvm-cov", "--workspace", "--ignore-filename-regex", $excluded, "--fail-under-lines", "90")
)

foreach ($step in $steps) {
    Write-Host "==> cargo $($step -join ' ')" -ForegroundColor Cyan
    & cargo @step
    if ($LASTEXITCODE -ne 0) {
        Write-Host "FAILED: cargo $($step[0])" -ForegroundColor Red
        exit $LASTEXITCODE
    }
}
Write-Host "All checks passed." -ForegroundColor Green
