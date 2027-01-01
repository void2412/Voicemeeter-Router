# Quickstart: Mic Tray Page

Build, run and log: see [the Mixer page](../001-mixer-page/quickstart.md). `cargo test` needs no Voicemeeter, shows no icon or overlay, and plays nothing.

## Before the manual check

- **Ask the user first.** Mic trays mute real strips, overlays lie over other windows, and sounds are heard. Not while they play a game or talk to somebody.
- Copy `settings.toml`; an older version of the application refuses a file with mic trays.
- Agree with the user on two strips and one cell that are free. Write down the mute of both strips and the send of the cell in Results before the first step. Nothing else is linked during the
  check. MicTray must not run.
- Write down the files in the folder `mic-trays`, if it is there already, and the user's hotkeys.
- Make a new test folder with a copy of a picture and of a WAV file for step 12. Only these copies are deleted, never a file of the user's.

## Manual check

| # | Do | Expect | Requirement |
|---|---|---|---|
| 1 | Open "Mic Tray", click "Add mic tray", choose the first agreed strip. Take the time | Window opens; icon in the tray, less than 30 seconds | US1, US2, FR-001 to FR-004, SC-007 |
| 2 | Click the icon 10 times slowly, double-click it 5 times, click it 4 times as fast as possible. Press Enter and Space on it, and Enter with the mouse on it. Drag it to another place, and drag it once more, release it and press Enter without moving the mouse. Note the order of Windows' messages for each | The log has one change for each click, two for each double-click. Enter and Space open the menu once; they and dragging change nothing | US1, FR-011, SC-005 |
| 3 | Mute the strip in Voicemeeter, on the Mixer page, and with a hotkey | Icon and tooltip follow each time | FR-007 to FR-009 |
| 4 | Link it also to the second agreed strip, mute one of them; click | Live; then both muted | FR-003, FR-011 |
| 5 | Link it only to the agreed cell; click | Only that send changes | US1 |
| 6 | Open the menu, mute with a hotkey meanwhile, choose "Mute" | Stays muted | FR-012 |
| 7 | Close Voicemeeter and start it again | Question mark, a click does nothing; then the state again, without a sound | FR-007, FR-018 |
| 8 | Drag the overlay: to the other screen, over the taskbar, against every edge; change its size with the corner | Always wholly visible; the program in front keeps the keyboard | US3, FR-014, FR-015 |
| 9 | "Bring overlay here", "Reset overlay position", sizes in menu and window | Menu and window show the same | US2, FR-005, FR-016 |
| 10 | Switch sounds on, mute and unmute with the hotkey 10 times | One sound each. In the log, "icon shows" and "overlay shows" follow "is" within 0.2 s and "plays" within 0.3 s, each time; "is" follows the line of the mute by not more than Voicemeeter needs to report it, which is noted | US4, FR-017, SC-002 |
| 11 | Choose an output, then one that is taken away; test sounds | Plays there; then nothing, and the window says so | FR-019 to FR-021 |
| 12 | Choose another colour, a picture, an own WAV file, both from the test folder; delete these two copies there; restart | All kept | US5, FR-022, FR-023, SC-004 |
| 13 | Add a second mic tray for the second agreed strip | Two icons; the overlays show names and are not on top of each other. With the first overlay switched off, the second still shows its name | FR-013, FR-016 |
| 14 | Restart Windows Explorer in the Task Manager, also with the window hidden | All icons come back, each with its real state; the window can be opened | FR-007 |
| 15 | Hide the window, then steps 3 and 10 again; "Exit" from a mic tray's menu, its switch on the page, then "Exit" of the application | As before, with the same limits; only this one goes, and comes back; then all icons and overlays are gone | FR-010, SC-002 |
| 16 | Steps 1, 2 and 13 of [spec 004](../004-system-tray/quickstart.md) | As there | - |
| 17 | Link three mic trays: to each agreed strip and to the cell, all with overlay and sounds on. Measure the processor cycles, hidden, for 30 seconds: without them, with them, and with all three overlays over the taskbar | At most 0.5% of one core more, both times | SC-006, FR-025 |
| 18 | With the window hidden, one mic tray for the first agreed strip, and a free key as a hotkey for that strip: a script presses it 100 times, at least 1 second apart, and the user mutes 10 times in Voicemeeter. The script compares the log, change by change | For each change one line "is", then one each of "icon shows", "overlay shows" and "plays" with the same state, within the limits of step 10: none missing and none twice. The user sees the overlay follow in Voicemeeter's changes | SC-002, SC-003 |
| 18a | The same hotkey 50 times as fast as the script can, 5 rounds | After each round icon, overlay and Voicemeeter have the same state, and no more "plays" than "is" | SC-003 |
| 19 | Put pictures of MicTray's icon and overlay, drawn by its code in the same colours and size, beside those of the application | The user finds them alike | SC-001 |

After step 12, write down which files it has added to `mic-trays`.

At the end, also if the check was broken off: delete the mic trays and the hotkey of the check, give both strips their mute and the cell its send back, compare them with what was written down, and take
away only the files in `mic-trays` that were written down as added.

## Results

### 2027-01-02, first check (T019), without overlay and sounds

With Input 4, Input 5 and the cell Input 4 in A5: no device and no sound. Before and after: both strips not muted, the cell off. A script moved the real mouse and pressed real keys; the log was counted.

| # | Outcome |
|---|---|
| 1 | Page, window and icon came. The time a user needs was not taken |
| 2 | 10 slow clicks, 5 double-clicks, 4 fast clicks: 10, 10 and 4 changes, each written once. So a double-click arrives as two clicks. Enter, Space, and Enter with the mouse on the icon opened the menu and changed nothing. Dragging away and back changed nothing. Windows' messages themselves were not written down; what they did is as [research 7](./research.md#7-clicks-and-keys-on-the-icon) expects |
| 4, 5 | As expected, also with "Mute" and "Unmute" of the window and of the menu |
| 14 | Only Windows' message that the taskbar has restarted was sent: both icons came back and worked. Explorer itself was not restarted |
| Icon | It showed the new state 0 to 30 ms after Voicemeeter had reported it |

Still open: 3 with a real hotkey and by hand in Voicemeeter, 6 with a real hotkey, 7 and 14 with real restarts, because they interrupt the user's sound and desktop; dragging the icon to another place; 16.

### 2027-01-02, second check (T040), first part

While the user played a game, so without real mouse or keys: clicks on the icons and in the windows were messages to them. With Input 4, Input 5 and the cell Input 4 in A5, own looks, and a silent
WAV file on a virtual cable. Before and after: both strips not muted, the cell off, settings the same. The test files in `mic-trays` were taken away.

| # | Outcome |
|---|---|
| 11, part | A chosen device and an own file are used. That it is heard there, and a device that is taken away, were not tried |
| 12, part | Own colour, picture and own sound are on icon, overlay, page and window, also after starting again. A picture that is missing gives the first colour. Windows' two dialogs were not opened |
| 13 | Three overlays below each other, each with its name |
| 17 | More than without mic trays (0.86% of one core): 0.19%, and 0.43% with the overlays at the place of the taskbar. The game covered the taskbar, so the second is to be measured again |
| 18, part | 108 changes, one every 0.37 s: for each one "is", "icon shows", "overlay shows" and "plays" with the same state, none missing and none twice. After "is", the icon took 1 to 13 ms, the overlay 1 to 4 ms, the sound 5 to 8 ms. Changed with clicks, not with a hotkey or in Voicemeeter |
| 18a, part | 5 rounds of 50 clicks within 0.2 s: 4 to 6 changes each, because the clicks within one step of 20 ms become one change, to what the last of them wants. At the end icon, overlay and sound had the state of Voicemeeter |
| Overlay | It came and changed over the game without taking the focus |

The user has tried dragging an overlay and changing its size (step 8) and finds both good. Still open: the rest of 8, 9 and 19, and what the parts above leave out.

### 2027-01-02, second check (T040), by the user

The user set up a mic tray for their own microphone, with two own sounds, and finds everything good.

| # | Outcome |
|---|---|
| 3, part | With the real hotkey: icon and overlay 1 to 5 ms after "is", the sound 5 to 20 ms after it |
| 7 | The connection to Voicemeeter was lost and came back 2.5 s later: question mark, then the real state, without a sound |
| 8, 12 | Dragging, size and own sounds are good. The user saw the looks and dialogs and had nothing to add |
| 15, part | "Exit" in its menu and the switch on the page: gone and back with the real state, without a sound |

Put off, see [the to-do list](../../docs/todo.md): dragging an icon (2), muting by hand in Voicemeeter (3), 6, 14 with a real restart of Explorer, 16, the processor use over the visible
taskbar (17), 18 with a hotkey, 19.
