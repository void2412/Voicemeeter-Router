# Quickstart: Hotkeys Page

Build, run and log: see [the Mixer page](../001-mixer-page/quickstart.md). `cargo test` needs no Voicemeeter, presses no key, opens no window and
asks for no permission.

## Before the manual check

- **Ask the user first.** Hotkeys mute real strips, and windows come to the front. Not while they play a game or talk to somebody.
- Copy `settings.toml`; an older version of the application refuses a file with hotkeys.
- Use a strip that is free, with the user's OK, and a key that nothing else uses. MicTray must have another key.
- Steps 13 to 17 need the user: they answer Windows' permission window.

## Manual check

| # | Do | Expect | Requirement |
|---|---|---|---|
| 1 | Open "Hotkeys", click "Add hotkey", choose the keys and the free strip. Take the time | Done in less than 30 seconds. The line shows action, keys and strip | US1, US4, FR-001 to FR-005, SC-001 |
| 2 | Bring another program to the front and press the keys; again with the window minimised and hidden | Muted and unmuted in Voicemeeter each time. The program in front gets the key too | US1, FR-007, FR-008, FR-017 |
| 3 | Hold the keys for 3 seconds | One change only | FR-010 |
| 4 | Do it with F13 to F24 from the user's mouse, and with a side button of the mouse; hold each for 3 seconds with "Push to talk" | As step 2; open for the whole 3 seconds | FR-005 |
| 5 | Choose keys, but press Escape; again, and click elsewhere; press the keys of another hotkey while choosing | The keys stay; no hotkey acts | FR-006 |
| 6 | Make "Push to talk" for the strip, and hold, release | Muted at once when it is made; open while held | US2, FR-013, FR-015 |
| 7 | Hold it and press Win+L; sign in again. The same with "Push to mute" | The log shows the mute of "Push to talk" within 1 second; "Push to mute" stays muted | FR-016 |
| 8 | Hold it and bring the Task Manager to the front, with the switch for administrator programs off | Muted within 1 second | FR-016 |
| 9 | Hold it and end the application with "Exit"; start it again | Muted before the end, and after the start | FR-015, FR-016 |
| 10 | Let a script press a free key 100 times, 50 to 200 ms each | 100 times open and muted in the log, muted at the end, each within 0.1 seconds | SC-002, SC-003 |
| 11 | "Push to talk" for one cell of the strip | Only that send changes; shown as muted on the Mixer page | US1, FR-014 |
| 12 | "Open Mixer page" and "Open Audio Flow page", from the tray and with an unsaved effect on Sound Fx | The page within 1 second; the question about the effect | US3, SC-004 |
| 13 | Switch "Also over programs that run as administrator" on, answer No | Off again, "You did not allow it." | US5, FR-022 |
| 14 | Again, answer Yes; bring the Task Manager to the front, press the keys, hold "Push to talk" | Works as in steps 2, 6 and 10 | US5, FR-021, SC-007 |
| 15 | End and start the application; sign out and in | Works without a question. Only one second process, and none after "Exit" | FR-022, FR-023 |
| 16 | Without administrator rights: try to change the task, to replace the copy | Refused both times | FR-024 |
| 17 | Switch it off, answer Yes | The process, the task and the folder in `Program Files` are gone; hotkeys still work elsewhere | FR-025 |
| 18 | Restart the application and look at the page and the settings file | All hotkeys as before; the file is readable | US4, FR-019, SC-005 |
| 19 | Measure the processor use, hidden, for 30 seconds: without hotkeys; with a key; with a mouse button while the mouse moves | At most 0.5% of one core more | SC-006, FR-020 |

Step 16 with these commands in an ordinary PowerShell; both must end with an error:

```powershell
schtasks /change /tn "Voicemeeter Router keys" /tr notepad.exe
New-Item "$env:ProgramFiles\Voicemeeter Router keys\test.txt"
```

At the end, delete the hotkeys of the check and give the strip back the mute it had.

## Results

2027-01-01, by the user with their own key (F22, "Toggle mute" for strip 1), not as the numbered steps. Their verdict: "done, worked". From the log:

| # | Outcome |
|---|---|
| 1 | Hotkey made and saved. The time was not measured |
| 2 | Muted and unmuted more than 20 times, twice of them while the window was hidden. Voicemeeter ignored the very first change; the application logged in again and repeated it after 0.8 seconds. Which program was in front is not known |
| 3 to 12, 18, 19 | Not run. "Push to talk", "Push to mute" and the two page actions have not been tried with real keys |
| 13 | Not run with Windows' own window |
| 14 | 2027-01-02, by the user: the switch was allowed at 03:34:02, and the second process reported itself 0.2 seconds later. F22 muted and unmuted strip 1 six times from 03:34:07 on, each time once, also with presses 0.35 seconds apart. Their verdict: "OK". Which program was in front is not in the log. "Push to talk" was not tried |
| 15 | Only one second process was running. Starting again without a question, and signing out and in: not run |
| 16, 17 | 2027-01-02, with a script instead of the switch: nine ways to change, delete or replace the task, the copy and the folder without rights, all "access denied". The task started without a question. After the removal the process, the task and the folder were gone. Read later from the running process: the second one has administrator rights, the application has none |
