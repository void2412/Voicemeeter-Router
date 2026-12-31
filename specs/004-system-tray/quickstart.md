# Quickstart: System Tray

Build, run and log: see [the Mixer page](../001-mixer-page/quickstart.md). `cargo test` needs no Voicemeeter, opens no window and shows no icon.

## Before the manual check

- **Ask the user first.** Windows appear and come to the front. Not while they play a game.
- Steps 9 to 11 change Windows' list of startup apps, and step 8 restarts the taskbar.

## Manual check

| # | Do | Expect | Requirement |
|---|---|---|---|
| 1 | Start the application, look beside the clock, also behind the arrow; point at the icon | One icon, with the name | US1, FR-001, FR-003 |
| 2 | Click it with the window behind others, minimised, maximised before hiding, and hidden | The window is in front, with the same size, place and page, in less than 1 second | US1, FR-004, SC-001 |
| 3 | Click ×, then Alt+F4, then "Close window" on the taskbar | Hidden each time. A notification only the first time ever | US2, FR-005, FR-007 |
| 4 | Hide it, rename a strip in Voicemeeter, look at the device's name in Windows | The new name within 5 seconds | US2, FR-006 |
| 5 | Hide and open it 20 times | One icon, one application in the Task Manager, no change in the log | SC-002, FR-010 |
| 6 | Compare the processor time of 1 minute minimised with 1 minute hidden, while sound plays | Hidden is not higher | SC-003 |
| 7 | Hide it, close Voicemeeter, start it again | The icon and its tooltip change within 5 seconds, both times | US3, SC-004 |
| 8 | End "Windows Explorer" in the Task Manager and start it again | The icon comes back | FR-001 |
| 9 | Tick "Start with Windows", hide the window, sign out and in | Signing out asks nothing. Then the icon is there, no window. The first click opens the window in its usual size | US4, FR-012 |
| 10 | Switch it off in the Task Manager's list, open the menu; tick it again | First no tick, then on in both | FR-013 |
| 11 | Untick it | It is gone from the Task Manager's list | FR-012 |
| 12 | Change an item on the Sound Fx page without saving, click ×, open the window; then hide it and choose "Exit" | The change is still there. With "Exit" the window opens and asks; "Cancel" keeps it running | FR-009 |
| 13 | Choose "Exit" without unsaved changes | Icon and application are gone within 2 seconds, no window appears | US2, SC-005 |
| 14 | Hide it, start the application again | One icon, and the window of the new one | Edge case |
| 15 | Use the menu with the keyboard: Win+B, arrows, Shift+F10, arrows, Escape | Everything can be reached; Escape closes the menu | FR-014 |
| 16 | Hide it on a second screen, switch that screen off, open it | It is on the screen that is left | Edge case |

## Results

**2026-12-31, risk 1, with a small test window**: hidden and shown 20 times, from normal, maximised, and minimised after maximised, and once
after a start without showing it. Each time it came back in front, with its size and place. Nothing was drawn while it was hidden (0 of 10
requests each time), and it was drawn again after coming back. The test itself reported 6 problems, because it expected a window that was
maximised before it was minimised to come back small. The test is corrected, also with minimised after normal.

**2027-01-01, the corrected test**: size, place and state right in all 20 rounds, nothing drawn while hidden. In round 10 the window came
back, but not in front of the others; the user may have clicked on something else at that moment. The test shows the window without a click,
and Windows promises the front only after one. With the real icon it came in front every time (step 2). The test now names the window that was
in front instead. It has not passed as a whole yet.

**2027-01-01, the release version, tried by the user, compared with the log and with Windows**:

| Step | Outcome |
|---|---|
| 1 | Right. The user finds the icon and the menu fine |
| 2 | Right: in front every time. The time was not measured. Not tried on purpose: minimised, maximised before hiding |
| 3 | × hides the window, with a notification the first time. Alt+F4 and the taskbar's "Close window" not tried |
| 5 | Opened about 7 times instead of 20, nothing unexpected in the log |
| 6 | Right: hidden 0.6 % of one core, minimised 2.8 % (three times 20 seconds each), with the window open 9.8 % (10 seconds) |
| 7 | Right: the icon changed within 5 seconds, both times |
| 8 | Right: the icon comes back |
| 9 | Ticked, and stands in Windows' list with `--hidden`. Signing out and in not tried |
| 12 | "Exit" opens the window and asks, "Cancel" keeps it running. × with unsaved changes not tried by itself |
| 13 | "Exit" ends the application. The time was not measured |
| 4, 10, 11, 14, 15, 16 | Not run |
| Click while a full-screen window is in front (risk 4) | Not run |

What was not run is in `docs/todo.md`, low priority (user, 2027-01-01).
