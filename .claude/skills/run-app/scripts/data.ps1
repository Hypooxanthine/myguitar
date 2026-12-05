# Dot-sourced by start.ps1 and stop.ps1: where the user's data is, and where
# a run keeps its backup.
$run = Join-Path $env:TEMP "myguitar-run"
$backup = Join-Path $run "backup"
$documents = Join-Path ([Environment]::GetFolderPath("MyDocuments")) "myguitar"
$data = @{
    "library.json" = Join-Path $documents "Library\library.json"
    "state.json"   = Join-Path $env:APPDATA "local.myguitar\state.json"
    "window.json"  = Join-Path $env:APPDATA "local.myguitar\window.json"
}
# With -WholeLibrary, the whole Documents\myguitar folder is copied here.
$wholeBackup = Join-Path $backup "Documents-myguitar"

# Relative path and hash of every file under $folder, to compare two trees.
function Get-TreeHashes([string]$folder) {
    if (-not (Test-Path $folder)) { return @() }
    $root = (Resolve-Path $folder).Path.TrimEnd("\") + "\"
    Get-ChildItem $folder -Recurse -File | ForEach-Object {
        "$($_.FullName.Substring($root.Length))|$((Get-FileHash $_.FullName -Algorithm MD5).Hash)"
    } | Sort-Object
}
