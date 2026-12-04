# Downloads the PDFium library the Viewer renders Scores with (ADR 0005):
# a pinned release of bblanchon/pdfium-binaries, checked against its SHA-256.
# Puts pdfium.dll and its license in pdfium/ (ignored by git).
# Usage: powershell -File scripts/fetch-pdfium.ps1   (does nothing if present)

$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..")

# Matches the `pdfium_8125` API of pdfium-render: change both together.
$release = "chromium/8125"
$sha256 = "9a964261760cff52570aabf038ab346d3a5034dd8b30d0d5fe8861235d356b8b"
$url = "https://github.com/bblanchon/pdfium-binaries/releases/download/$release/pdfium-win-x64.tgz"

$target = "pdfium"
if (Test-Path "$target/pdfium.dll") { exit 0 }

$temporary = Join-Path ([System.IO.Path]::GetTempPath()) "myguitar-pdfium-$PID"
New-Item -ItemType Directory -Force $temporary | Out-Null
try {
    $archive = Join-Path $temporary "pdfium.tgz"
    Write-Host "Downloading PDFium $release..."
    Invoke-WebRequest -Uri $url -OutFile $archive -UseBasicParsing
    $actual = (Get-FileHash -Algorithm SHA256 $archive).Hash.ToLowerInvariant()
    if ($actual -ne $sha256) {
        throw "PDFium archive checksum mismatch: expected $sha256, got $actual"
    }
    tar -xzf $archive -C $temporary
    if ($LASTEXITCODE -ne 0) { throw "Could not extract the PDFium archive" }
    New-Item -ItemType Directory -Force $target | Out-Null
    Copy-Item (Join-Path $temporary "bin/pdfium.dll") $target
    Copy-Item (Join-Path $temporary "LICENSE") (Join-Path $target "LICENSE")
    Write-Host "PDFium is in $target/."
}
finally {
    Remove-Item -Recurse -Force $temporary
}
