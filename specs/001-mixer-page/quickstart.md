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
- No single per-bus step is over 6 dB; a bus change over 6 dB uses `FadeTo`
- Moving a strip's overall level keeps the balance between its buses
- Turning on a send, unmuting and choosing a device never write a level
- A failed or unconfirmed write shows an error and returns to the reported value
- Nothing is written when disconnected, on another edition, or at start and exit
- Only Voicemeeter's virtual devices can be renamed, and the right pin is used after an earlier rename
- Each kind of wrong settings entry is named
- Every control on the page can be reached and used with the keyboard

## Run

```powershell
cargo run --release
```

## Smoke test with Voicemeeter

Save the current setup first: Voicemeeter menu → Save Settings. Use a strip and bus that are not in use.

| # | Do | Expect | Spec |
|---|---|---|---|
| 1 | Start the application and close it again | Nothing changed in Voicemeeter or Windows | SC-006 |
| 2 | Compare the grid with Voicemeeter | Names, mutes, levels, devices and 64 sends match | SC-001 |
| 3 | Click a cell | Only that send changes | US2 |
| 4 | Move a cell's fader | Only that strip's level in that bus changes. In Voicemeeter, right-click the A1-B3 buttons to see it | FR-007 |
| 5 | Give two cells different levels, then move the strip's overall fader | The difference stays | FR-008 |
| 6 | Change routing, a level and a mute in Voicemeeter | The page follows within 1 second | SC-004 |
| 7 | Press Home, then End, on a bus fader | The level glides and does not jump | FR-013 |
| 8 | Pick another device for an unused A bus, then none | Voicemeeter shows the same | US3 |
| 9 | Rename a virtual strip and choose "both" | New name on the page, in Voicemeeter and in Windows sound settings within 5 seconds, no administrator prompt | SC-008 |
| 10 | Clear that name | Position on the page, original name in Windows | FR-022 |
| 11 | Rename a device in Windows | The heading offers "Apply to Windows", and nothing changes until it is clicked | FR-021 |
| 12 | Quit Voicemeeter, then start it | Message, then the grid returns by itself | FR-014 |
| 13 | Change "Strip" to "Channel" and restart | The word is kept everywhere on the page | US5 |
| 14 | Make the window small | Cells scroll, headings stay | Edge cases |
| 15 | Read the log | One line for each change made above | FR-015 |
