# Runs every check, Rust then UI: formatting, lints and types, tests and
# coverage (90% of lines minimum on each side).
# Usage: powershell -File scripts/check.ps1   (after `npm install` once)

$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..")

# Hardware glue, not unit-testable: window startup and audio device setup.
$excluded = 'crates[\\/](app[\\/]src[\\/]main\.rs|audio[\\/]src[\\/]output\.rs)$'

$steps = @(
    @("cargo", "fmt", "--all", "--check"),
    @("cargo", "clippy", "--workspace", "--all-targets", "--", "-D", "warnings"),
    @("cargo", "llvm-cov", "--workspace", "--ignore-filename-regex", $excluded, "--fail-under-lines", "90"),
    @("npm", "run", "format:check"),
    @("npm", "run", "check"),
    @("npm", "run", "coverage")
)

foreach ($step in $steps) {
    $command, $arguments = $step
    Write-Host "==> $($step -join ' ')" -ForegroundColor Cyan
    & $command @arguments
    if ($LASTEXITCODE -ne 0) {
        Write-Host "FAILED: $($step -join ' ')" -ForegroundColor Red
        exit $LASTEXITCODE
    }
}
Write-Host "All checks passed." -ForegroundColor Green
