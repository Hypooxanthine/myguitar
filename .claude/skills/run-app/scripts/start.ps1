# Backs up the user's myguitar data, then starts `npm run tauri dev` with
# the WebView's DevTools protocol (CDP) on port 9222, and waits until the
# page answers. Stop with stop.ps1, which restores the data.
#   start.ps1                 backs up library.json, state.json, window.json
#   start.ps1 -WholeLibrary   also every Score PDF: import, reimport and
#                             delete become safe to try
#   start.ps1 -Again          relaunches after stop.ps1 -Restart, on the data
#                             as the run left it; the backup is kept as it is
param([switch]$WholeLibrary, [switch]$Again)
$ErrorActionPreference = "Stop"
# Does nothing (exit code 3) unless VS Code has the Windows focus.
. "$PSScriptRoot\focus.ps1"
$refusal = Get-FocusRefusal "Code", "Code - Insiders"
if ($refusal) { $refusal; exit 3 }
. "$PSScriptRoot\data.ps1"
$root = Resolve-Path "$PSScriptRoot\..\..\..\.."

if (Get-Process myguitar -ErrorAction SilentlyContinue) {
    throw "myguitar is already running: close it first (or run stop.ps1)."
}
if ($Again) {
    if (-not (Test-Path $backup)) { throw "No run to start again: use start.ps1 without -Again." }
} elseif (Test-Path $backup) {
    throw "A backup from an earlier run is still in ${backup}: run stop.ps1 to restore it first."
}

if (-not $Again) {
    New-Item -ItemType Directory -Force $backup | Out-Null
    foreach ($name in $data.Keys) {
        if (Test-Path $data[$name]) { Copy-Item $data[$name] (Join-Path $backup $name) }
        # Missing before the run: stop.ps1 deletes what the run creates.
        else { New-Item -ItemType File (Join-Path $backup "$name.absent") | Out-Null }
    }
    if ($WholeLibrary) {
        if (Test-Path $documents) {
            robocopy $documents $wholeBackup /MIR /NFL /NDL /NJH /NJS /NP | Out-Null
            if ($LASTEXITCODE -ge 8) { throw "Could not back up ${documents} (robocopy $LASTEXITCODE)." }
            $count = (Get-ChildItem $wholeBackup -Recurse -File).Count
            "Backed up the whole $documents ($count files)"
        } else {
            New-Item -ItemType File "$wholeBackup.absent" | Out-Null
        }
    }
    "Backed up the user's data to $backup"
}

$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = "--remote-debugging-port=9222"
$log = Join-Path $run "app.log"
$process = Start-Process cmd.exe -ArgumentList "/c", "npm run tauri dev > `"$log`" 2>&1" `
    -WorkingDirectory $root -WindowStyle Hidden -PassThru
Set-Content (Join-Path $run "pid") $process.Id

# A cold build takes minutes.
$deadline = (Get-Date).AddMinutes(10)
while ((Get-Date) -lt $deadline) {
    try {
        $pages = Invoke-RestMethod http://127.0.0.1:9222/json -TimeoutSec 2
        if ($pages | Where-Object { $_.type -eq "page" }) {
            "Ready: CDP on http://127.0.0.1:9222, log in $log"
            exit 0
        }
    } catch {}
    if ($process.HasExited) { break }
    Start-Sleep -Seconds 2
}
Get-Content $log -Tail 30
throw "The app did not start: see $log, then run stop.ps1."
