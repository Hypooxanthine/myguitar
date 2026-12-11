---
name: run-app
description: Launch myguitar for real (npm run tauri dev) and drive it as a user would: real keys, text, clicks and wheel through Windows, native file dialogs included; the page read, waited on and screenshot through the WebView's DevTools protocol; the user's data, PDFs included if needed, backed up and restored. Use to check any user-visible change in the real app, to run a test session, or when asked to run, start, try or screenshot the app.
---

# Run and drive myguitar

Unit tests run the UI in jsdom, which has no WebView2, no layout and no OS input. Whatever depends on those (browser accelerators such as Alt+Left, mouse side buttons, wheel, native dialogs, rendering, focus moves when the list reorders) is only proven in the real app. Run it after every user-visible change, and report what could not be checked.

The scripts are in `scripts/`, next to this file. Run them from the repo root. Below, `$S` is `.claude/skills/run-app/scripts`.

## Only while VS Code has the focus

`start.ps1` and `input.ps1` act on the user's desktop: a window that opens, the cursor that moves, keys that are pressed. So they do nothing unless the Windows focus is on VS Code (or, for `input.ps1`, on myguitar, which it brings to the front itself). Otherwise they print `SKIPPED: VS Code does not have the Windows focus...` and exit with code 3. `cdp.mjs` and `stop.ps1` always run: they do not touch the desktop, and the data must always be restored.

On `SKIPPED`:

- Do not retry in a loop and do not try to take the focus: the user is working elsewhere.
- Write down the check you meant to make: what you would have done (the command) and what it should show.
- Go on with the task. What the DOM can show through `cdp.mjs` can still be checked if the app is running. If `start.ps1` was skipped, nothing could be checked in the real app.
- At the end of the task, list those checks in your report as not done, and **offer the user to run them now**, asking them to keep VS Code in the foreground and leave the mouse and keyboard alone meanwhile.

## 1. Start

```powershell
powershell -File $S/start.ps1                 # navigating, opening, zooming, tagging, renaming
powershell -File $S/start.ps1 -WholeLibrary   # also import, reimport, delete, damaged files
```

It refuses to start if myguitar is already running, or if a backup from an earlier run was never restored. Otherwise it:

1. Backs up the user's data to `%TEMP%\myguitar-run\backup`:
   - `Documents\myguitar\Library\library.json`: Scores, Tags, Zoom, Last opened;
   - `%APPDATA%\local.myguitar\state.json`: metronome, Tool, Open score;
   - `%APPDATA%\local.myguitar\window.json`: the window's position, size, maximized;
   - with `-WholeLibrary`, the whole `Documents\myguitar` folder, every Score PDF included (a few hundred MB at most; a copy takes seconds).

   A file missing before the run is deleted again by `stop.ps1`.
2. Starts `npm run tauri dev`, with `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9222`. The log goes to `%TEMP%\myguitar-run\app.log`. A Rust change is rebuilt there: a cold build can take minutes.
3. Waits until the page answers on CDP.

The app opens on the user's real Library and state. **Without `-WholeLibrary`, never import, reimport or delete Scores, nor annotate them**, nor touch their PDFs or Annotations (`Library\<id>.annotations.json`): the backup would not cover them. With it, anything goes, even damaging `library.json` or a stored PDF by hand.

### Restart: what persists

```powershell
powershell -File $S/stop.ps1 -Restart    # closes the window, keeps the backup
powershell -File $S/start.ps1 -Again     # relaunches on the data as the run left it
```

The app writes `state.json` and `window.json` only when it exits on its own: `stop.ps1` closes the window first (as the user would), and kills only what is left. Between the two, change files on disk to set up a scene (the Library flags a Score's PDF as missing only at launch).

## 2. Look: `cdp.mjs`

```bash
node $S/cdp.mjs snap                      # what the user sees, one line per thing
node $S/cdp.mjs eval "<JS expression>"    # its value as JSON; promises awaited
node $S/cdp.mjs eval - < script.js        # the same, from a file: no quoting trouble
node $S/cdp.mjs wait "<JS expression>" [ms]   # until truthy (default 5000 ms)
node $S/cdp.mjs locate "<query>"          # centre of an element, CSS pixels
node $S/cdp.mjs errors                    # uncaught errors and console.error
node $S/cdp.mjs shot <file.png>           # screenshot of the page
```

- **Start with `snap`**: the Tool shown, the focused element, then every heading, button, field, option, status and alert, with its state (`pressed`, `selected`, `disabled`, `checked`, `value=`, `scrollTop=`); dialog and menu content is marked `[dialog]` / `[menu]`. It is cheaper than a screenshot and tells the state exactly.
- A **query** is a CSS selector, or `text=Name` for the visible element whose accessible name is Name (aria-label, else its label or text, aria-hidden parts left out). `text=` looks among buttons, options, links and inputs first, so `text=Delete` is the dialog's button when one is open; `text=Name@2` takes the second match. The same queries work in `eval` through `__run.find(query)` (an array) — e.g. `__run.find('text=Tempo')[0].value`.
- `errors` lists what happened since the first `cdp.mjs` call on this page: run `snap` once right after starting.
- `shot` captures the page only: no native dialog, datalist popup, tooltip or cursor. To see those, use `input.ps1 -Shot`. **Look at every screenshot** with the Read tool: a blank or error frame means the check failed.
- Put screenshots, fixtures and temporary files in the session's scratchpad, not in the repo.
- To prove that the WebView never navigated or reloaded on its own, set a marker first (`window.__mark = 1`) and check it is still there after each input.

Useful reads: `document.querySelector('section[aria-label]')` is the Library or Viewer (the Metronome has none: its `h1`); `.position .visually-hidden` is the Viewer's "Pages 3–4 of 7"; `.level` its Zoom; `.summary` the Library's "5 of 554 scores"; `.app-error` an action that failed.

## 3. Act like a user: `input.ps1`

```powershell
& $S/input.ps1 -Button Left -At "text=Two pages"          # click an element
& $S/input.ps1 -Button Left -Double -At "text=Layla"      # open a Score
& $S/input.ps1 -Button Right -At "text=Layla"             # context menu
& $S/input.ps1 -Button Left -Shift -At "text=Tears"       # Shift/Ctrl+click
& $S/input.ps1 -Key F2; & $S/input.ps1 -Text "New title" -Key Enter
& $S/input.ps1 -Key PageDown -Times 3
& $S/input.ps1 -Key Left -Alt                             # Back
& $S/input.ps1 -Key D0 -Ctrl                              # Ctrl+0 (Add/Subtract: numpad + and -)
& $S/input.ps1 -Button X1                                 # mouse back; X2 forward
& $S/input.ps1 -Wheel 3                                   # 3 notches down; -3 up
& $S/input.ps1 -Wheel -1 -Ctrl -At "text=Page"            # zoom in over the page
& $S/input.ps1 -Button Left -At "text=Annotation on page 1: x" -DragX 40 -DragY 20   # drag by CSS pixels
& $S/input.ps1 -Shot C:\...\window.png                    # the window as on screen
```

- It brings the window to the front, moves the cursor (to the element of `-At`, to `-X`/`-Y` in CSS pixels of the page, else the window's centre), then sends real input through Windows (`keybd_event` with scan codes, `SendInput` Unicode text, `mouse_event`): modifiers down, text, key, wheel, button, modifiers up. It waits 0.5 s after.
- With `-DragX`/`-DragY`, the button is pressed, the cursor moved by that many CSS pixels in ten steps, then released: a drag rather than a click.
- Key names are `System.Windows.Forms.Keys` names: `Left`, `PageDown`, `Space`, `F2`, `Delete`, `Back`, `Apps` (context menu key), `D0` for the 0 above the letters.
- `-Text` types any characters whatever the keyboard layout (the user's is French AZERTY: never send letter keys to type text).
- **Call it with `&` from PowerShell**, not `powershell -File`: `-File` mangles arguments holding double quotes. And PowerShell reads curly quotes “ ” as quotes: put such text in single quotes (`-At 'text=Use “Blues”'`).
- A failed `-At` (nothing visible matches) throws and stops the rest of the command line: good, nothing is sent blind.

Events dispatched from the page with CDP or `dispatchEvent` skip the OS and WebView2's own handling. To prove a shortcut or a mouse gesture, always send it with `input.ps1`. DOM events are only for setting up a scene.

The input really reaches the user's desktop: do not run it while the user is typing elsewhere.

### Native dialogs: Import files and Import folders

Windows' own dialogs, in the user's language (French: "Ouvrir", "Sélectionner un dossier"). `-Window "<title regex>"` aims input at them; `-At` does not work there.

```powershell
& $S/input.ps1 -Button Left -At "text=Import files"; Start-Sleep 1
& $S/input.ps1 -Window "^Ouvrir$" -Text "C:\...\fixtures" -Key Enter       # go to the folder
& $S/input.ps1 -Window "^Ouvrir$" -Text '"a.pdf" "b.pdf"' -Key Enter       # pick files
& $S/input.ps1 -Button Left -At "text=Import folders"; Start-Sleep 1
& $S/input.ps1 -Window "^S.lectionner un dossier$" -Text "C:\...\folder" -Key Enter   # goes into it
& $S/input.ps1 -Window "^S.lectionner un dossier$" -Key Tab; & $S/input.ps1 -Window "^S.lectionner un dossier$" -Key Enter
```

Check where you are with `-Window "." -Shot file.png` before confirming.

### Test PDFs

Make them in the scratchpad rather than importing the user's own:

```bash
python $S/fixtures.py <scratchpad>/fixtures
```

`files/` holds "Zz Test Links" (5 pages, the 3rd landscape, Links 1→3, 1→middle of 5, 5→1), "Zz Test Seven" (7 pages) and "Zz Test Broken" (not a PDF); `folder/` holds Scores in the subfolders "Final Fantsy" (a typo of the user's Tag "Final Fantasy": Similar tags) and "FF XVII" (a number apart: not similar), one untagged, and a copy of Seven (a duplicate). Every page prints its number, top and bottom. For other cases, import `pdf()` from the script: pages of any size, Links to any place. Edit a source and Reimport to test Reimport.

## 4. Stop

```powershell
powershell -File $S/stop.ps1
```

It closes the window, kills the whole process tree (killing only `myguitar.exe` leaves Vite on port 5173), then restores the data: the whole folder by mirror if it was backed up, then the three files, all checked by hash, and removes the backup. **Always run it**, even after a failure. Then check that it reports "Restored" and that nothing is left listening.

**Close myguitar as soon as you no longer need it**: run `stop.ps1` once the last check is done, before going back to the code, writing the report, ending your turn or asking the user anything. Never leave the window open at the end of a turn, nor after `stop.ps1 -Restart` without the `start.ps1 -Again` that follows. If a fix needs another look, stop now and start again later: a fresh start costs little. Before your report, confirm that no `myguitar` process is left (`Get-Process myguitar -ErrorAction SilentlyContinue` prints nothing).

## Report

Write it only once myguitar is closed (see Stop). Say what was driven with real input and what only through the DOM. Name the screenshots you looked at. Say which part of the change was not exercised in the real app (sound, for one, cannot be heard). If a script was `SKIPPED` for lack of focus, list the checks it prevented and offer to run them now (see above).
