# Stops what start.ps1 started (npm, Vite, the app) and puts the user's
# data back as it was before the run, checked by hash.
#   stop.ps1           stops and restores
#   stop.ps1 -Restart  only stops the app, keeping the backup: start.ps1
#                      -Again then relaunches it on the data as the run left
#                      it, to check what persists across restarts
param([switch]$Restart)
$ErrorActionPreference = "Stop"
. "$PSScriptRoot\data.ps1"

# Close the window first, as a user would: the app saves its state
# (state.json, window.json) only when it exits on its own.
$app = Get-Process myguitar -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 }
if ($app) {
    $app | ForEach-Object { $_.CloseMainWindow() | Out-Null }
    if (-not $app.WaitForExit(10000)) { "The window did not close within 10 s: killed, its state not saved." }
}
$pidFile = Join-Path $run "pid"
if (Test-Path $pidFile) {
    # The whole tree: killing the app alone leaves Vite on port 5173.
    taskkill /T /F /PID (Get-Content $pidFile) 2>$null | Out-Null
    Remove-Item $pidFile
}
Get-Process myguitar -ErrorAction SilentlyContinue | Stop-Process -Force -Confirm:$false
Start-Sleep -Seconds 1
$left = Get-NetTCPConnection -LocalPort 5173, 9222 -State Listen -ErrorAction SilentlyContinue
if ($left) { "Still listening, check by hand: port(s) $($left.LocalPort -join ', ')" }
if ($Restart) {
    "Stopped; the backup stays in $backup. Relaunch with start.ps1 -Again."
    exit 0
}

if (-not (Test-Path $backup)) {
    "No backup to restore."
    exit 0
}
# The whole library first: it holds library.json, which is then put back
# from its own backup (the same file).
if (Test-Path "$wholeBackup.absent") {
    if (Test-Path $documents) { Remove-Item -Recurse -Force $documents }
} elseif (Test-Path $wholeBackup) {
    robocopy $wholeBackup $documents /MIR /NFL /NDL /NJH /NJS /NP | Out-Null
    if ($LASTEXITCODE -ge 8) { throw "Could not restore ${documents} (robocopy $LASTEXITCODE): the backup stays in ${backup}." }
    if (Compare-Object (Get-TreeHashes $wholeBackup) (Get-TreeHashes $documents)) {
        throw "$documents differs from its backup: the backup stays in ${backup}."
    }
    "Restored the whole $documents"
}
foreach ($name in $data.Keys) {
    $saved = Join-Path $backup $name
    if (Test-Path (Join-Path $backup "$name.absent")) {
        if (Test-Path $data[$name]) { Remove-Item $data[$name] }
        continue
    }
    if (-not (Test-Path $saved)) { continue }
    Copy-Item $saved $data[$name] -Force
    if ((Get-FileHash $saved).Hash -ne (Get-FileHash $data[$name]).Hash) {
        throw "$name was not restored: the backup stays in ${backup}."
    }
}
Remove-Item -Recurse $backup
"Restored the user's data; nothing left running."
