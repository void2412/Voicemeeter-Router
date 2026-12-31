# Quickstart: Sound Fx Page

Build, run and log: see [the Mixer page](../001-mixer-page/quickstart.md). `cargo test` needs no Voicemeeter.

## Before the manual check

- **Ask the user first.** These steps change real sound settings. Use a strip and a bus that are not in use, at low volume.
- In Voicemeeter, save the settings (Menu > Save Settings), and load them again afterwards.
- Restart the application after a test that connected another program to Voicemeeter.

## Manual check with real audio

| # | Do | Expect | Requirement |
|---|---|---|---|
| 1 | Open Sound Fx, create a noise remover within 30 seconds, then one item of each type, change values, save, restart | All are there with the same values. Nothing about Voicemeeter is in the log | US1, SC-001, SC-003, SC-006 |
| 2 | Name an item like another one, in capitals | It cannot be saved; the page says where the name is used | FR-006 |
| 3 | Let someone without audio knowledge look for "silence my microphone while I am not speaking" | They choose Noise Gate | US2, SC-002 |
| 4 | Edit, rename and delete items, with mouse and with keyboard only. Leave with unsaved changes | Only that item changes; the page asks before anything is lost | US3, FR-016 |
| 5 | Press Fx on a strip, then "Add effects" | The main window comes to the front with Sound Fx | US4 |
| 6 | Set an equalizer by hand in Voicemeeter. Switch an item on, then another one, then off | Voicemeeter shows each; at the end the one set by hand is back | US5, SC-012 |
| 7 | Switch each type on and off once, at the places named beside it | Only that part of Voicemeeter changes, and all of it comes back | SC-005, SC-009 |
| 8 | Listen while switching a strong compressor and an equalizer with +12 dB on and off | The sound rises gradually; no jump, no crackling | SC-010 |
| 9 | Change a value in Voicemeeter while an item is on | "Changed in Voicemeeter" within a second; nothing is written | SC-011 |
| 10 | Edit an item that is on in two places. Drag a band, then cancel; again, then save | Heard at once in both; back after cancel; kept after save. The same after "Discard" with "Exit" in the tray menu | SC-013 |
| 11 | Switch a Reverb on for a strip. Choose one bus | A warning while none is chosen; then it is heard on that bus only | US6 |
| 12 | Switch a Delay on while all echoes are off in Voicemeeter's delay, then switch one on there | Silent, and the note beside the item says why; then it is heard | US6 |
| 13 | Close Voicemeeter and open an Fx window. Start it again | Switches unavailable, with the reason; afterwards everything is as before, and nothing was written | FR-023 |
| 14 | Compare the curve on the page with Voicemeeter's equalizer window | The same shape | FR-011 |
| 15 | Speak with a Voice Changer on, and switch a Noise Remover on and off | Both work; no gap that disturbs | FR-021 |
| 16 | Leave items on, use the application as usual, look at the log | No "ms between two steps" while switching or editing | Plan |

## Results

**2026-12-30**, on the real Voicemeeter Potato:

- The user tried effects on strips and buses while listening to music and a voice, and reported that everything worked well. That
  covers steps 8 to 11 and 15, without a separate result for each.
- Step 7: done by the test `real_voicemeeter_effects` for the types that fit on Hardware In 5 and B3, see
  [research.md](./research.md) 5.
- Step 16: the log of 80 minutes has no error and no refused change. 7 steps took 50 to 155 ms. None was during a switch or
  an edit; most came a few seconds before one, probably from opening an Fx window.
- The user noticed that A1 kept playing the reverb after the item was deleted, and missed the reverb and delay of the buses.
  Both were changed afterwards (FR-027a, FR-027b) and are not tried on the real Voicemeeter yet.
- Not reported yet: step 1 (restart), 2 to 6, 12, 13 and 14.
