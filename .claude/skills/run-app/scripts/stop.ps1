# Stops what start.ps1 started (npm, Vite, the app) and puts the user's
# data back as it was before the run.
$ErrorActionPreference = "Stop"
$run = Join-Path $env:TEMP "myguitar-run"
$backup = Join-Path $run "backup"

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

$data = @{
    "library.json" = Join-Path ([Environment]::GetFolderPath("MyDocuments")) "myguitar\Library\library.json"
    "state.json"   = Join-Path $env:APPDATA "local.myguitar\state.json"
    "window.json"  = Join-Path $env:APPDATA "local.myguitar\window.json"
}
if (-not (Test-Path $backup)) {
    "No backup to restore."
    exit 0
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
