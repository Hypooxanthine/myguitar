# Runs every check, Rust then UI: formatting, lints and types, tests and
# coverage (95% of lines minimum on each side), then the release build (MSI).
# Usage: powershell -File scripts/check.ps1   (after `npm install` once)

$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..")

# Hardware glue, not unit-testable: window startup, audio device setup and
# loading the PDFium DLL.
$excluded = 'crates[\\/](app[\\/]src[\\/]main\.rs|audio[\\/]src[\\/]output\.rs|pdf[\\/]src[\\/]binding\.rs)$'

# Release builds are not incremental by default, so every check recompiled our
# crates from scratch (~17 s). Incremental trades a little optimization for a
# ~3 s rebuild; a real release (`npm run tauri build`) stays fully optimized.
$env:CARGO_PROFILE_RELEASE_INCREMENTAL = "true"

# The PDF tests render with the real PDFium.
& (Join-Path $PSScriptRoot "fetch-pdfium.ps1")

$steps = @(
    @("cargo", "fmt", "--all", "--check"),
    @("cargo", "clippy", "--workspace", "--all-targets", "--", "-D", "warnings"),
    @("cargo", "llvm-cov", "--workspace", "--ignore-filename-regex", $excluded, "--fail-under-lines", "95"),
    @("npm", "run", "format:check"),
    @("npm", "run", "check"),
    @("npm", "run", "coverage"),
    @("npm", "run", "tauri", "build")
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
