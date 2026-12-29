# Quickstart: Check the Mixer Page

## Needed

- Windows 10 or 11, 64-bit, and Rust stable with the Microsoft C++ build tools
- For the smoke test: Voicemeeter Potato running. Turn speakers and headphones down first.

## Automatic checks (no Voicemeeter needed)

```powershell
cargo test
cargo clippy -- -D warnings
```

Must be covered by tests, using the fakes:

- Levels are clamped to -60 and +12 dB, for cells, strips and buses
- No single per-bus step is over 6 dB; a bus change over 6 dB, or during a running fade, uses `FadeTo`
- The faders of strips and cells do not move each other, and always add up to what Voicemeeter reports
- Turning on a send, unmuting and choosing a device never write a level
- A failed or unconfirmed write shows an error and returns to the reported value
- A control shows the user's target while its change is pending, also during a fade
- Nothing is written when disconnected, when the connection is refused, on another edition, or at start and exit,
  except that VAIO extensions that are off are switched on, once each time
- An output device of any kind is available while Voicemeeter lists it, and unavailable when it does not
- Only Voicemeeter's virtual devices can be renamed, and the right pin is used after an earlier rename
- Windows follows the names of Voicemeeter, but not before the user has chosen it
- Each kind of wrong settings entry is named
- Every control on the page can be reached and used with the keyboard

## Run

```powershell
cargo run --release
```

## Smoke test with Voicemeeter

Before any step that changes something, save the current setup: Voicemeeter menu → Save Settings. Do step 19
afterwards, even if only some steps were run. Use a strip and bus that are not in use.

| # | Do | Expect | Spec |
|---|---|---|---|
| 1 | Start the application and close it again | Nothing changed in Voicemeeter or Windows | SC-006 |
| 2 | Compare the grid with Voicemeeter | Names, mutes, levels, devices and 64 sends match. The user can say within 5 seconds where a strip goes | SC-001, SC-002 |
| 2a | Drag strip 8 above strip 2 and bus 7 right after bus 1, then restart the application | The order stays, cells are in line with their headings, and Voicemeeter's window is unchanged | FR-004a |
| 2b | Choose an icon for a strip and for a bus, restart the application, then choose "None" | The strip's is on the left, the bus's on the right; they stay after the restart and go away | FR-008o |
| 2c | Open a strip with the arrow beside its name | Its microphone or ASIO inputs and the applications that play into it are listed; all strips are closed after a restart | FR-009a, FR-009b |
| 2d | Move the slider and mute an application there; compare with the Windows volume mixer | Both show the same | FR-009c |
| 2e | Add an application that is playing to another strip, then click it again in the window | It moves there within 2 seconds; then it returns to the default device | FR-009e |
| 2f | Add an application by "Browse" that is closed, then start it and play something | "Waiting", then it plays through the strip | FR-009d, FR-009e |
| 2g | Drag an application that is playing by its icon or name onto another strip | That strip is marked while the mouse is over it, and the application moves there | FR-009g, FR-009h |
| 2h | Play something in an application under an open strip, then lower its volume there | A bright bar moves in its slider and stays left of the knob | FR-009i |
| 2i | Under a strip whose device an application has opened by itself, click "Show here too" in the window for adding | It is listed under both strips and still plays where it did | FR-009j |
| 2j | Choose a microphone for a free hardware strip, then "No input device" | The strip hears it; then the strip is as before | FR-009d |
| 3 | Click an empty cell, mute it with its speaker icon, unmute it, click beside the controls | It appears, turns red, turns normal, becomes empty. Only that send changes | US2 |
| 4 | Move a cell's fader | Only that strip's level in that bus changes. In Voicemeeter, right-click the A1-B3 buttons to see it | FR-007 |
| 4a | Double-click a fader that is not at 83% | It glides to 83%, and Voicemeeter shows 0 dB | FR-008a |
| 4b | Right-click a strip whose device is not in use, choose another format, click Apply, then set it back | The Windows sound panel shows the same list and the new format | FR-008b |
| 4c | After 4b, change the format of the same device in the Windows sound panel. Repeat with the application closed, then open it | Within about 3 seconds the format chosen in the application is back | FR-008k
| 4d | Click "Show VAIO Control Panel" in the window of strip 1 and of B1 | It shows I/O 1 and I/O 6 | FR-008l
| 4e | Note names, levels and the ASIO patch. Set the buffer of an unused strip to 6144, then back. Look in the VAIO Control Panel each time | It shows the chosen buffer, and everything noted is unchanged | FR-008m
| 5 | Give two cells different levels, move the strip's fader, then restart the application | The cells' faders stay, the sound follows. After the restart all faders are where they were | FR-008c |
| 6 | Change routing, a level and a mute in Voicemeeter | The page follows within 1 second | SC-004 |
| 7 | Press Home on a bus fader, then drag it quickly to about 0 dB, changing direction on the way | The level glides and does not jump | FR-013 |
| 8 | Pick another device for an unused A bus, then none | Voicemeeter shows the same | US3 |
| 8a | With an ASIO device on A1, patch one of its inputs to an unused strip, then set it back to "-" | Voicemeeter's System Settings show the same | FR-008j |
| 8b | Start the application twice | The first one closes | FR-012b |
| 9 | Right-click a virtual strip, rename it with "Keep all names in Windows the same as in Voicemeeter" checked | New name on the page, in Voicemeeter and in Windows sound settings within 5 seconds, no administrator prompt | SC-008 |
| 10 | Clear that name | Position on the page, original name in Windows | FR-022 |
| 10a | Type the name of another strip in the window of an unused one, then close the window without renaming. Give two strips the same name in Voicemeeter, then undo it | A warning while typing; a sign beside both names on the page, which goes away again | FR-022a |
| 11 | Rename a strip in Voicemeeter, then its device in Windows, then a strip in Voicemeeter while the application is closed | Windows has the name from Voicemeeter within 5 seconds, the last time after opening the application | FR-021 |
| 12 | Quit Voicemeeter, then start it | Message, then the grid returns by itself | FR-014 |
| 13 | Change "Strip" to "Channel" and restart | The word is kept everywhere on the page | US5 |
| 14 | Make the window small, turn the wheel over cells and over headings, then make it large again | Headings and cells always stay in line; nothing moves when everything fits | Edge cases |
| 15 | Mute and unmute a strip and a bus | Only that mute changes; no level changes | US3 |
| 16 | Choose a USB device for an unused A bus, unplug it, plug it in again | "Unavailable" appears within 1 second of Windows removing it, and goes away again | FR-010 |
| 17 | Drag a cell's fader up and down for 10 seconds, staying below 0 dB | Movement looks smooth, and the log has no "between two steps" warning for that time | Plan, performance |
| 18 | Read the log | One line for each change made above | FR-015 |
| 19 | Voicemeeter menu → Load Settings, and put back any Windows device names that were changed | Everything is as before | |
