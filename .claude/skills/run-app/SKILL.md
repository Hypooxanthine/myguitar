---
name: run-app
description: Launch myguitar for real (npm run tauri dev) and drive it as a user would: real keys and mouse buttons through Windows, the page read and screenshot through the WebView's DevTools protocol, the user's data backed up and restored. Use to check any user-visible change in the real app, or when asked to run, start, try or screenshot the app.
---

# Run and drive myguitar

Unit tests run the UI in jsdom, which has no WebView2, no layout and no OS input. Whatever depends on those (browser accelerators such as Alt+Left, mouse side buttons, scrolling, rendering, focus) is only proven in the real app. Run it after every user-visible change, and report what could not be checked.

The scripts are in `scripts/`, next to this file. Run them from the repo root.

## Only while VS Code has the focus

`start.ps1` and `input.ps1` act on the user's desktop: a window that opens, the cursor that moves, keys that are pressed. So they do nothing unless the Windows focus is on VS Code (or, for `input.ps1`, on myguitar, which it brings to the front itself). Otherwise they print `SKIPPED: VS Code does not have the Windows focus...` and exit with code 3. `cdp.mjs` and `stop.ps1` always run: they do not touch the desktop, and the data must always be restored.

On `SKIPPED`:

- Do not retry in a loop and do not try to take the focus: the user is working elsewhere.
- Write down the check you meant to make: what you would have done (the command) and what it should show.
- Go on with the task. What the DOM can show through `cdp.mjs` can still be checked if the app is running. If `start.ps1` was skipped, nothing could be checked in the real app.
- At the end of the task, list those checks in your report as not done, and **offer the user to run them now**, asking them to keep VS Code in the foreground and leave the mouse and keyboard alone meanwhile.

## 1. Start

```powershell
powershell -File .claude/skills/run-app/scripts/start.ps1
```

It refuses to start if myguitar is already running, or if a backup from an earlier run was never restored. Otherwise it:

1. Backs up the user's data to `%TEMP%\myguitar-run\backup`:
   - `Documents\myguitar\Library\library.json`: Scores, Tags, Zoom, Last opened;
   - `%APPDATA%\local.myguitar\state.json`: metronome, Tool, Open score;
   - `%APPDATA%\local.myguitar\window.json`: the window's position, size, maximized.

   A file missing before the run is deleted again by `stop.ps1`.
2. Starts `npm run tauri dev`, with `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9222`. The log goes to `%TEMP%\myguitar-run\app.log`.
3. Waits until the page answers on CDP. A cold build can take minutes; run it in the background if needed.

The app opens on the user's real Library and state. **Only use actions that change the files above**: navigating, opening, turning pages, zooming, tagging, renaming, filtering. **Never import, reimport or delete Scores**: they add or remove PDFs in the Library, which the backup does not cover.

## 2. Look: `cdp.mjs`

```bash
node .claude/skills/run-app/scripts/cdp.mjs eval "<JS expression>"
node .claude/skills/run-app/scripts/cdp.mjs shot <file.png>
```

- `eval` prints the value as JSON and awaits promises. Use it to read state, such as which Tool is shown (`section[aria-label=Viewer]`, `[role=listbox]` for the Library), the page status or `scrollTop`.
- `eval` can also set up a scene through the DOM: `.click()` a button, or dispatch a `keydown` on a focused element.
- `shot` saves a PNG of the page. **Look at it** with the Read tool: a blank or error frame means the check failed.
- Put screenshots and temporary files in the session's scratchpad, not in the repo.

To prove that the WebView never navigated or reloaded on its own, set a marker first (`window.__mark = 1`) and check it is still there after each input.

## 3. Act like a user: `input.ps1`

```powershell
powershell -File .claude/skills/run-app/scripts/input.ps1 -Key Left -Alt
powershell -File .claude/skills/run-app/scripts/input.ps1 -Key Add -Ctrl
powershell -File .claude/skills/run-app/scripts/input.ps1 -Button X1          # mouse back
powershell -File .claude/skills/run-app/scripts/input.ps1 -Button Left -X 300 -Y 200
powershell -File .claude/skills/run-app/scripts/input.ps1 -Wheel 3           # 3 notches down; -3 up
powershell -File .claude/skills/run-app/scripts/input.ps1 -Wheel -1 -Ctrl    # zoom in
```

- It brings the window to the front, moves the cursor (by default to the window's centre) and sends real input through Windows (`keybd_event`, `mouse_event`), then waits 0.5 s.
- Key names are `System.Windows.Forms.Keys` names, such as `Left`, `PageDown`, `Space`, `F2` or `A`.
- `-X`/`-Y` are measured from the window's top left corner, title bar included.

Events dispatched from the page with CDP or `dispatchEvent` skip the OS and WebView2's own handling. To prove a shortcut or a mouse gesture, always send it with `input.ps1`. DOM events are only for setting up a scene.

The input really reaches the user's desktop: do not run it while the user is typing elsewhere.

## 4. Stop

```powershell
powershell -File .claude/skills/run-app/scripts/stop.ps1
```

It kills the whole process tree, because killing only `myguitar.exe` leaves Vite on port 5173. It then restores both files, checks them by hash, and removes the backup. **Always run it**, even after a failure. Then check that it reports "Restored" and that nothing is left listening.

## Report

Say what was driven with real input and what only through the DOM. Name the screenshots you looked at. Say which part of the change was not exercised in the real app. If a script was `SKIPPED` for lack of focus, list the checks it prevented and offer to run them now (see above).
