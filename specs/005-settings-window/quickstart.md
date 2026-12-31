# Quickstart: Settings Window

Build, run and log: see [the Mixer page](../001-mixer-page/quickstart.md). `cargo test` needs no Voicemeeter, opens no window and does not
touch Windows' list of startup apps.

## Before the manual check

- The user allowed on 2027-01-01 to close and start the application without asking. Still not while they play a game.
- **Ask the user first** about steps 2 to 4, or let them do these: they change Windows' list of startup apps. At the end it is as the user wants it.

## Manual check

| # | Do | Expect | Requirement |
|---|---|---|---|
| 1 | Click "Settings" at the bottom of the side bar, click it again with the window behind the main one | One window with three switches, in front. Hardware acceleration is no longer in the side bar | US1, FR-001, FR-002, FR-010 |
| 2 | With the window open, change "Start with Windows" in the tray menu; then with the switch, and open the menu | Switch and tick are always the same, within 1 second | FR-006 |
| 3 | Switch it off in the Task Manager's list, click on the settings window | The switch is off | FR-006 |
| 4 | Open "Settings", press Tab and twice Space, then Escape, without the mouse | "Start with Windows" changes and changes back; Escape closes the window | FR-005 |
| 5 | Switch "Keep running in the tray" off, click × | Application and icon are gone within 2 seconds. No notification | US2, FR-007, SC-003 |
| 6 | Start it again, start a new item on the Sound Fx page, click × | It asks; "Cancel" keeps it running | US2, FR-007 |
| 7 | Minimise it with that item unsaved, "Close window" on the taskbar | The window comes back and asks | FR-007 |
| 8 | Switch "Keep running in the tray" on, click × | Hidden, the icon stays, the settings window is gone too | US2, FR-008 |
| 9 | Change "Hardware acceleration", read the text, do what it says | After the start the switch is as chosen and the text is gone. Change it back the same way | US3, FR-009, SC-002 |
| 10 | Right-click the name of a virtual strip, look at "Keep all names in Windows the same as in Voicemeeter" | A switch, on or off as before | FR-011, SC-005 |

## Results

2027-01-01, release build, Voicemeeter Potato. The controls were operated through Windows' accessibility interface, × by the message
that the button and the taskbar send. The mouse and keyboard were not used.

| # | Result |
|---|---|
| 1 | Passed. A second click opens no second window; it was tried with the settings window in front, not behind |
| 2, 3, 4 | Open. The user put them off; they are in the low-priority list of [the to-do list](../../docs/todo.md) |
| 5 | Passed. The application and its icon were gone after 0.1 seconds. That no notification came was not looked at |
| 6 | Passed, with a new item that had a name. An empty new item loses nothing, so there is no question |
| 7 | Passed. The minimised window came back and asked; "Discard" ended the application |
| 8 | Passed. The application stayed, both windows were gone |
| 9 | Passed in both directions. The application was ended with × instead of "Exit". Processor use with the window open: about 3% of one core with acceleration, 57% without |
| 10 | Passed. The switch is on, as before |

Found and fixed: Windows gave a screen reader empty names for the grey explanations, also on the other pages.
