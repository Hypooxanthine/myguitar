# Sends real Windows input to a myguitar window, as a user would: it goes
# through the OS and WebView2, unlike events dispatched from the page.
#   input.ps1 -Key Left -Alt [-Times 3]   a key, with optional -Ctrl -Shift -Alt
#   input.ps1 -Text "Blues"               types text (any characters)
#   input.ps1 -Button Left -At "text=Two pages"   on an element (see cdp.mjs locate)
#   input.ps1 -Button Left -X 300 -Y 200  at a point, in CSS pixels of the page
#   input.ps1 -Button Left -Double -At "text=Some score"
#   input.ps1 -Wheel 3 [-Ctrl] [-Shift] [-At ...]   notches down (negative: up)
#   input.ps1 -Button Left -At "text=Some note" -DragX 40 -DragY 20
#                                         press, move by CSS pixels, release
#   input.ps1 -Window "^Open$" -Text "C:\x.pdf" -Key Enter   a native dialog
#   input.ps1 -Shot C:\...\shot.png       a screenshot of the window, as on screen
# Keys are System.Windows.Forms.Keys names (Left, PageDown, Space, A, F2,
# Delete, Apps for the context menu key...). Buttons: Left, Right, Middle,
# X1 (back), X2 (forward). Without -At or -X/-Y, the pointer goes to the
# centre of the page. Order: pointer, modifiers down, text, key, wheel,
# button, modifiers up; then the screenshot.
param(
    [string]$Key,
    [int]$Times = 1,
    [string]$Text,
    [switch]$Ctrl,
    [switch]$Shift,
    [switch]$Alt,
    [ValidateSet("Left", "Right", "Middle", "X1", "X2")][string]$Button,
    [switch]$Double,
    [int]$Wheel = 0,
    [string]$At,
    [int]$X = -1,
    [int]$Y = -1,
    # With -Button: a drag by this many CSS pixels instead of a click.
    [int]$DragX = 0,
    [int]$DragY = 0,
    # A regex on the title of another window of myguitar, such as a file
    # dialog. Default: the main window.
    [string]$Window,
    [string]$Shot
)
$ErrorActionPreference = "Stop"
if (-not ($Key -or $Text -or $Button -or $Wheel -or $Shot)) {
    throw "Give -Key, -Text, -Button, -Wheel or -Shot."
}
# Does nothing (exit code 3) unless VS Code or myguitar has the Windows focus:
# myguitar, because this script brings it to the front.
. "$PSScriptRoot\focus.ps1"
$refusal = Get-FocusRefusal "Code", "Code - Insiders", "myguitar"
if ($refusal) { $refusal; exit 3 }
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;
public static class Input {
  [StructLayout(LayoutKind.Sequential)] public struct Rect { public int Left, Top, Right, Bottom; }
  [StructLayout(LayoutKind.Sequential)] public struct Point { public int X, Y; }
  [StructLayout(LayoutKind.Sequential)] struct KeyInput { public ushort Vk, Scan; public uint Flags, Time; public IntPtr Extra; public int Pad1, Pad2; }
  [StructLayout(LayoutKind.Sequential)] struct InputItem { public uint Type; public KeyInput Key; }
  public delegate bool EnumProc(IntPtr window, IntPtr data);
  [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr context);
  [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr window);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr window);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr window, out Rect rect);
  [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr window, ref Point point);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr window);
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc proc, IntPtr data);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetWindowText(IntPtr window, StringBuilder text, int size);
  [DllImport("user32.dll")] public static extern uint MapVirtualKey(uint code, uint type);
  [DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, UIntPtr extra);
  [DllImport("user32.dll")] public static extern void mouse_event(uint flags, uint dx, uint dy, uint data, UIntPtr extra);
  [DllImport("user32.dll")] static extern uint SendInput(uint count, InputItem[] inputs, int size);
  // Visible top-level windows of the given processes, with their titles.
  public static List<KeyValuePair<IntPtr, string>> Windows(HashSet<uint> processes) {
    var found = new List<KeyValuePair<IntPtr, string>>();
    EnumWindows((window, data) => {
      uint owner;
      GetWindowThreadProcessId(window, out owner);
      if (processes.Contains(owner) && IsWindowVisible(window)) {
        var title = new StringBuilder(256);
        GetWindowText(window, title, 256);
        found.Add(new KeyValuePair<IntPtr, string>(window, title.ToString()));
      }
      return true;
    }, IntPtr.Zero);
    return found;
  }
  // Types text as Unicode characters, whatever the keyboard layout.
  public static void Type(string text) {
    foreach (char c in text) {
      var down = new InputItem { Type = 1, Key = new KeyInput { Scan = c, Flags = 4 } };
      var up = new InputItem { Type = 1, Key = new KeyInput { Scan = c, Flags = 4 | 2 } };
      SendInput(2, new[] { down, up }, Marshal.SizeOf(typeof(InputItem)));
      System.Threading.Thread.Sleep(15);
    }
  }
}
"@
# Physical pixels everywhere, whatever the display scaling.
[Input]::SetProcessDpiAwarenessContext([IntPtr]-4) | Out-Null

$ids = [System.Collections.Generic.HashSet[uint32]]::new()
Get-Process myguitar -ErrorAction SilentlyContinue | ForEach-Object { $ids.Add([uint32]$_.Id) | Out-Null }
if ($ids.Count -eq 0) { throw "myguitar is not running." }
$main = (Get-Process myguitar | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1).MainWindowHandle
$hwnd = $main
if ($Window) {
    $all = [Input]::Windows($ids)
    $hwnd = ($all | Where-Object { $_.Value -match $Window } | Select-Object -First 1).Key
    if (-not $hwnd) { throw "No myguitar window titled /$Window/: $(($all | ForEach-Object { $_.Value }) -join ' | ')" }
}
if (-not $hwnd) { throw "No myguitar window." }
[Input]::SetForegroundWindow($hwnd) | Out-Null

# The page's top left corner on screen, and its CSS pixel size.
$origin = New-Object Input+Point
[Input]::ClientToScreen($hwnd, [ref]$origin) | Out-Null
$scale = [Input]::GetDpiForWindow($hwnd) / 96.0
$rect = New-Object Input+Rect
[Input]::GetWindowRect($hwnd, [ref]$rect) | Out-Null

if ($At) {
    if ($hwnd -ne $main) { throw "-At finds elements of the page: not with -Window." }
    $found = node "$PSScriptRoot\cdp.mjs" locate $At
    if ($LASTEXITCODE -ne 0) { throw "Cannot locate ${At}: $found" }
    $place = $found | ConvertFrom-Json
    $X, $Y = $place.x, $place.y
}
if ($X -ge 0 -and $Y -ge 0) {
    $atX = $origin.X + [int]($X * $scale)
    $atY = $origin.Y + [int]($Y * $scale)
} else {
    $atX = [int](($rect.Left + $rect.Right) / 2)
    $atY = [int](($rect.Top + $rect.Bottom) / 2)
}
if ($Button -or $Wheel -or $At -or $X -ge 0) {
    [Input]::SetCursorPos($atX, $atY) | Out-Null
}
Start-Sleep -Milliseconds 300

$KEYUP = 2
$EXTENDED = 1
function Send-Key([byte]$code, [bool]$extended, [bool]$up) {
    $flags = ([int]$extended * $EXTENDED) -bor ([int]$up * $KEYUP)
    # The scan code too: the page reads event.code from it (Ctrl+0...).
    $scan = [byte]([Input]::MapVirtualKey($code, 0) -band 0xFF)
    [Input]::keybd_event($code, $scan, $flags, [UIntPtr]::Zero)
}

$modifiers = @()
if ($Ctrl) { $modifiers += 0x11 }
if ($Shift) { $modifiers += 0x10 }
if ($Alt) { $modifiers += 0x12 }
foreach ($modifier in $modifiers) { Send-Key $modifier $false $false }

if ($Text) { [Input]::Type($Text) }

if ($Key) {
    $code = [byte][System.Windows.Forms.Keys]$Key
    # Arrows, the navigation block and the context menu key are extended.
    $extended = $code -in (33..40 + 45, 46, 93)
    foreach ($time in 1..$Times) {
        Send-Key $code $extended $false
        Send-Key $code $extended $true
        if ($Times -gt 1) { Start-Sleep -Milliseconds 120 }
    }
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

if ($Button) {
    # Down and up flags of mouse_event, and the X button number.
    $flags = @{ Left = 0x2, 0x4; Right = 0x8, 0x10; Middle = 0x20, 0x40; X1 = 0x80, 0x100; X2 = 0x80, 0x100 }
    $data = @{ X1 = 1; X2 = 2 }[$Button]
    if (-not $data) { $data = 0 }
    $clicks = if ($Double) { 2 } else { 1 }
    if ($DragX -or $DragY) {
        # Pressed, moved in small steps as a hand would, then released.
        [Input]::mouse_event($flags[$Button][0], 0, 0, $data, [UIntPtr]::Zero)
        $steps = 10
        foreach ($step in 1..$steps) {
            Start-Sleep -Milliseconds 20
            $toX = $atX + [int]($DragX * $scale * $step / $steps)
            $toY = $atY + [int]($DragY * $scale * $step / $steps)
            [Input]::SetCursorPos($toX, $toY) | Out-Null
        }
        Start-Sleep -Milliseconds 50
        [Input]::mouse_event($flags[$Button][1], 0, 0, $data, [UIntPtr]::Zero)
    } else {
        foreach ($click in 1..$clicks) {
            [Input]::mouse_event($flags[$Button][0], 0, 0, $data, [UIntPtr]::Zero)
            [Input]::mouse_event($flags[$Button][1], 0, 0, $data, [UIntPtr]::Zero)
            if ($Double) { Start-Sleep -Milliseconds 60 }
        }
    }
}

[array]::Reverse($modifiers)
foreach ($modifier in $modifiers) { Send-Key $modifier $false $true }
Start-Sleep -Milliseconds 500

if ($Shot) {
    [Input]::GetWindowRect($hwnd, [ref]$rect) | Out-Null
    $width, $height = ($rect.Right - $rect.Left), ($rect.Bottom - $rect.Top)
    $bitmap = New-Object System.Drawing.Bitmap $width, $height
    $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
    $graphics.CopyFromScreen($rect.Left, $rect.Top, 0, 0, $bitmap.Size)
    $bitmap.Save($Shot, [System.Drawing.Imaging.ImageFormat]::Png)
    $graphics.Dispose(); $bitmap.Dispose()
    "saved $Shot"
}
