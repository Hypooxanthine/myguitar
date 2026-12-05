# Dot-sourced by start.ps1 and input.ps1: they act on the user's desktop, so
# they only run while the user is not working in another window. They call
# Get-FocusRefusal and, if it returns a message, print it and exit with code 3
# having done nothing. (An `exit` here would not stop the dot-sourcing script.)
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class Foreground {
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);
}
"@

# $null when the foreground window belongs to one of $Allowed, else why not.
function Get-FocusRefusal([string[]]$Allowed) {
    $owner = 0
    [Foreground]::GetWindowThreadProcessId([Foreground]::GetForegroundWindow(), [ref]$owner) | Out-Null
    $name = (Get-Process -Id $owner -ErrorAction SilentlyContinue).ProcessName
    if ($name -in $Allowed) { return $null }
    if (-not $name) { $name = "none" }
    "SKIPPED: VS Code does not have the Windows focus (foreground: $name). Nothing was done.`n" +
    "Note the check you meant to make, go on, and offer it to the user at the end of the task."
}
