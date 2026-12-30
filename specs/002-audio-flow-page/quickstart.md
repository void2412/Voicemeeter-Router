# Quickstart: Audio Flow Page

Build, run and log: see [the Mixer page](../001-mixer-page/quickstart.md). `cargo test` needs no Voicemeeter.

## Before the manual check

- These steps change real routing. Do them with the user's agreement, on a strip and bus that are not in use, at low volume.
- In Voicemeeter, save the settings (Menu > Save Settings), and load them again afterwards.
- Restart the application after a test that connected another program to Voicemeeter.

## Manual check with real audio

The user reported on 2026-12-30 that they had done this check. They gave no result for each step.

| # | Do | Expect | Requirement |
|---|---|---|---|
| 1 | Open Audio Flow and touch nothing. Compare with Voicemeeter and the Windows volume mixer | Every route has a line and no other line exists. The applications are those of the volume mixer and the added ones. Nothing is in the log | US1, SC-001, SC-009, SC-011 |
| 2 | Turn a send on and off in Voicemeeter | Its line appears and disappears within a second | SC-005 |
| 3 | Point at an application, a strip and an output device | Its whole path stands out, and nothing that only shares a bus with it. The device an application is heard on is found within 10 seconds | FR-009, SC-002 |
| 3a | Take an added item that is not in use off the page with its × | It is gone, and no route changed | FR-006, FR-032 |
| 4 | Drag a playing application to another strip | It is heard there within 2 seconds, and the line moves | US2, SC-003 |
| 5 | Drag a microphone to a free hardware strip that an application plays into | Both are heard, and both lines are shown | US2 |
| 6 | Hold a second microphone over that strip, then over Virtual In 1 | First what is replaced, then why it is not possible | FR-017 |
| 7 | Drag the strip to a bus, and the bus to a device | The Mixer page shows the same | US3, SC-004 |
| 8 | Drag B1 to a device | Nothing changes, and the reason is shown | FR-016 |
| 9 | Move the slider and use the mute of one item in each section | Only that item changes, also in Windows or Voicemeeter. A mute is heard within half a second | US4, SC-010, SC-012 |
| 10 | Look at an ASIO device. Change its volume in Windows while it plays | Its slider is unavailable, with the reason. The change is not heard | FR-030 |
| 10a | Open the window for A1's device while a strip uses an ASIO input | It says which strips would lose their microphone | US3 |
| 11 | Remove one line of each kind, by mouse and by keyboard | Only that route is gone; no volume changed | US5, SC-006 |
| 12 | Play something, then mute its strip | Dots move as far as the device; then they stop after the strip within half a second | US6, SC-007 |
| 13 | Switch off animations in Windows and restart the application | Nothing moves; lines with sound are brighter and thicker | FR-010 |
| 14 | Add an output, restart, take it off again | It stays over the restart; no route changes | US7 |
| 14a | Point at the × of an output that a spare bus uses, then click it | The bus is named; then it has no output device, and the device is gone | US7, FR-005 |
| 15 | Add an application that is closed and a microphone that is not in use | Both are on the page without a line, and nothing is in the log | US8, SC-014 |
| 15c | Drag that microphone to a spare strip, then click its × | The strip is named first; then it has no input device, and the microphone is gone | FR-032 |
| 15a | Drag that application to a strip, start it and play something | A dashed line, then it plays through the strip | US8 |
| 15b | Click the name and the Fx button of a strip and a bus, and the output device of A2. Do the same on the Mixer page while the windows are open | The windows of the Mixer page, each only once | US9, SC-013 |
| 15c | Look at the sliders in all four sections while sound plays | A bar moves in each item that carries sound, as on the Mixer page | FR-026 |
| 16 | Watch the processor use while sound plays | Below 10% of one core; no "ms between two steps" in the log, and no gaps in the sound | SC-008 |
