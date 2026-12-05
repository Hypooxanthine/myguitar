# Sends real Windows input to the myguitar window, as a user would: it goes
# through the OS and WebView2, unlike events dispatched from the page.
#   input.ps1 -Key Left -Alt          a key, with optional -Ctrl -Shift -Alt
#   input.ps1 -Button X1 [-X 300 -Y 200]
#   input.ps1 -Wheel 3 [-Ctrl] [-Shift]   notches down (negative: up)
# Keys are System.Windows.Forms.Keys names (Left, PageDown, Space, A, F2...).
# Buttons: Left, Right, Middle, X1 (back), X2 (forward). -X/-Y are from the
# window's top left corner; by default its centre.
param(
    [string]$Key,
    [switch]$Ctrl,
    [switch]$Shift,
    [switch]$Alt,
    [ValidateSet("Left", "Right", "Middle", "X1", "X2")][string]$Button,
    [int]$Wheel = 0,
    [int]$X = -1,
    [int]$Y = -1
)
$ErrorActionPreference = "Stop"
if (-not $Key -and -not $Button -and -not $Wheel) { throw "Give -Key, -Button or -Wheel." }
# Does nothing (exit code 3) unless VS Code or myguitar has the Windows focus:
# myguitar, because this script brings it to the front.
. "$PSScriptRoot\focus.ps1"
$refusal = Get-FocusRefusal "Code", "Code - Insiders", "myguitar"
if ($refusal) { $refusal; exit 3 }
Add-Type -AssemblyName System.Windows.Forms
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class Input {
  [StructLayout(LayoutKind.Sequential)] public struct Rect { public int Left, Top, Right, Bottom; }
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr window);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr window, out Rect rect);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, UIntPtr extra);
  [DllImport("user32.dll")] public static extern void mouse_event(uint flags, uint dx, uint dy, uint data, UIntPtr extra);
}
"@

$window = (Get-Process myguitar | Where-Object { $_.MainWindowHandle -ne 0 } |
    Select-Object -First 1).MainWindowHandle
if (-not $window) { throw "No myguitar window." }
[Input]::SetForegroundWindow($window) | Out-Null
$rect = New-Object Input+Rect
[Input]::GetWindowRect($window, [ref]$rect) | Out-Null
$atX = if ($X -ge 0) { $rect.Left + $X } else { [int](($rect.Left + $rect.Right) / 2) }
$atY = if ($Y -ge 0) { $rect.Top + $Y } else { [int](($rect.Top + $rect.Bottom) / 2) }
[Input]::SetCursorPos($atX, $atY) | Out-Null
Start-Sleep -Milliseconds 300

$KEYUP = 2
$EXTENDED = 1
function Send-Key([byte]$code, [bool]$extended, [bool]$up) {
    $flags = ([int]$extended * $EXTENDED) -bor ([int]$up * $KEYUP)
    [Input]::keybd_event($code, 0, $flags, [UIntPtr]::Zero)
}

$modifiers = @()
if ($Ctrl) { $modifiers += 0x11 }
if ($Shift) { $modifiers += 0x10 }
if ($Alt) { $modifiers += 0x12 }
foreach ($modifier in $modifiers) { Send-Key $modifier $false $false }

if ($Key) {
    $code = [byte][System.Windows.Forms.Keys]$Key
    # Arrows and the navigation block are extended keys.
    $extended = $code -in 33..40 + 45, 46
    Send-Key $code $extended $false
    Send-Key $code $extended $true
}

if ($Wheel) {
    # One notch is 120; Windows counts away from the user as positive.
    $MOUSEEVENTF_WHEEL = 0x800
    foreach ($notch in 1..[math]::Abs($Wheel)) {
        $data = [uint32][uint32]::MaxValue + 1 - 120
        if ($Wheel -lt 0) { $data = 120 }
        [Input]::mouse_event($MOUSEEVENTF_WHEEL, 0, 0, $data, [UIntPtr]::Zero)
        Start-Sleep -Milliseconds 150
    }
}

[array]::Reverse($modifiers)
foreach ($modifier in $modifiers) { Send-Key $modifier $false $true }

if ($Button) {
    # Down and up flags of mouse_event, and the X button number.
    $flags = @{ Left = 0x2, 0x4; Right = 0x8, 0x10; Middle = 0x20, 0x40; X1 = 0x80, 0x100; X2 = 0x80, 0x100 }
    $data = @{ X1 = 1; X2 = 2 }[$Button]
    if (-not $data) { $data = 0 }
    [Input]::mouse_event($flags[$Button][0], 0, 0, $data, [UIntPtr]::Zero)
    [Input]::mouse_event($flags[$Button][1], 0, 0, $data, [UIntPtr]::Zero)
}
Start-Sleep -Milliseconds 500
