---

description: "Task list for the Mic Tray page"
---

# Tasks: Mic Tray Page

**Input**: Design documents from `specs/007-mic-tray-page/`

**Prerequisites**: [plan.md](./plan.md), [spec.md](./spec.md), [research.md](./research.md),
[data-model.md](./data-model.md), [contracts/](./contracts/), [quickstart.md](./quickstart.md)

**Tests**: Included, because constitution Principles I and V require them. Each test task comes before the code it checks and must fail
first. Tests sit in the file they test and use the existing fakes. No test shows an icon or overlay, plays a sound or opens a dialog.

**Organization**: One phase for each user story, by priority.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Can be done at the same time as other [P] tasks next to it (different files, nothing missing)
- **[Story]**: The user story it belongs to
- **REVIEWER FIRST**: The tests can open or mute a microphone, or damage the settings file. The reviewer writes these test cases before the code (`AGENTS.md`)
- **ASK FIRST**: Changes a real mute, shows something over other windows or plays a sound. Get the user's OK right before running it

---

## Phase 1: Setup

- [X] T001 On branch `007-mic-tray-page`, confirm that `cargo test` and `cargo clippy --all-targets -- -D warnings` pass before anything is changed. Add `tiny-skia` and `image` in the versions that `Cargo.lock` has, `image` with only the formats of `contracts/external-interfaces.md`, Accepted files, and the feature for the colour dialog to `Cargo.toml`. `Cargo.lock` must not get a new package (`plan.md`, Technical Context)

---

## Phase 2: Foundational

**Purpose**: Mic trays in the settings file, and their real state. Every story needs both

- [X] T002 REVIEWER FIRST: Write tests in a new `src/mics.rs`, named in `src/main.rs`, and in `src/settings.rs`: the example of `contracts/external-interfaces.md` is read and written back; a file without mic trays loads and is written without them; every missing entry has its first value; a colour with a mistake in it is refused and is no missing picture; each broken rule for the number, `Mic.apply_to`, `Mic.live`, `Mic.muted`, `Mic.size`, `Mic.live_sound`, `Mic.muted_sound` and `Mic.output` in `data-model.md` is refused with the name of the entry, above all a file name that leads out of the folder; a number is not given again after its mic tray was deleted, and is free after a new start; the stamp is new after a change of the links and after a lost connection, and is not in the file; a failed saving changes neither the file nor what is shown; a file `settings.tmp` that is there already stays byte for byte, and no temporary file of the application's is left after saving and after a failed saving; only a name that is taken leads to the next one, and the present tests with a folder of that name stay as they are (depends on T001)
- [X] T003 Write the mic tray in `src/mics.rs` with `Mic.apply_to`, `Mic.live`, `Mic.muted`, `Mic.overlay`, `Mic.size`, `Mic.place`, `Mic.sounds`, `Mic.live_sound`, `Mic.muted_sound` and `Mic.output` as defined in `data-model.md`, the number and the stamp of `data-model.md`, Stamp, `Settings.mics` with its checks, and the temporary file as in `plan.md`, Pictures and sound files, in `src/settings.rs` (depends on T002)
- [X] T004 REVIEWER FIRST: Write tests in `src/mixer.rs` and `src/mics.rs` for the state in `data-model.md`, State: strip, bus, cell and empty cell; a change that was only asked for does not count; nothing is known before the first report and after the connection is lost; muted only if all targets are (depends on T003)
- [X] T005 Write `reported` in `src/mixer.rs` and the state in `src/mics.rs` as in `plan.md`, Muting. What the pages show stays as it is (depends on T004)

**Checkpoint**: The application behaves as before. Mic trays can be kept, and their state is known.

---

## Phase 3: User Story 1 - See and Change the Mute From the Tray (Priority: P1) 🎯 MVP

**Goal**: An icon for each mic tray that shows the real state, and mutes with a click or from its menu.

**Independent Test**: Add a mic tray for a strip, mute the strip in Voicemeeter and see the icon change. Click the icon and see the strip unmuted in
Voicemeeter.

- [X] T006 [P] [US1] REVIEWER FIRST: Write tests in `src/mics.rs` for Click, Mute and Unmute in `data-model.md`, Changes, with strips, buses and cells mixed, some and all muted, each target checked by itself: two clicks on a mixed group open all of it; "Mute" from the menu or the window and then a click on an icon that still shows live mutes; a hotkey that changes a target and changes it back, also within the same step as the next click, ends the wish; a click on an icon that shows live while a hotkey, a page or another mic tray has asked for a mute still mutes; two and three quick clicks on the same icon before Voicemeeter answers, and one between the answer and the new picture; "Mute" never unmutes, whatever the state is by then; nothing while unknown; an "Unmute" or a click from before a change of the links, or from before a lost connection that is back, does nothing, and a new one works; the same after the mic tray was deleted and another one added; every row of "A wish", also that no notification comes after the wanted state was reported once (depends on T005)
- [X] T007 [US1] Write these changes and the wish in `src/mics.rs`. `is_muted` and the writing of a mute in `src/app.rs` and the names of targets in `src/hotkeys_page.rs` become functions that both use, not written twice (depends on T006)
- [X] T008 [P] [US1] Write tests in a new `src/mic_art.rs`, named in `src/main.rs`: the three symbols differ in shape without colour; the ink is readable on a light and a dark colour; a symbol can be made in the sizes of the tray (depends on T005)
- [X] T009 [US1] Write the symbols in `src/mic_art.rs`, taken over from MicTray as in `research.md` 3 (depends on T008)
- [X] T010 [US1] REVIEWER FIRST: Write tests in `src/tray.rs` with a stand-in for the calls to Windows: the entries of the menu that belong to this story (names and state, "Mute" or "Unmute", "Mic Tray page", "Start with Windows", "Exit") for each state, in order, and the change with its stamp that each one sends; a message goes to the icon whose number it has, and one with an unknown number to none; the sequences of `research.md` 7: a selection directly after the release of the button is a click, two of them are two; one without it, after something else, and every one from the keyboard opens the menu; a release without a selection does nothing; a second message while the menu is open does nothing; the tooltip with names that are too long, which keeps the state and splits no character; every row of "What is shown, for each icon" in `data-model.md`: a refused change to live takes the icon away and adds it at once, in this order, and tries again until it is taken; until then no message from it does anything, also if taking away is refused; a refused version counts as not added, one of several icons refused after the taskbar has restarted; the application's own icon counts as missing when it alone is refused, and as there when only a mic tray's is. The existing tests stay unchanged (depends on T007, T009)
- [X] T011 [US1] Let `src/tray.rs` have several icons as in `plan.md`, Icons and menus: added, changed, taken away, tried again for each one, and added again after the taskbar restarts; the menu with the entries of T010. The application's own icon must work exactly as before, also while mic trays come and go (depends on T010)
- [X] T012 [US1] REVIEWER FIRST: Write tests in `src/app.rs` with the stand-in for the tray and the fake Voicemeeter: a click and the menu mute with the same writes and log lines as a hotkey, also while the window is hidden; "Push to mute" and a click in the same step, in both orders, leave it muted, also after the key is released; the same with "Mute" from a menu that was open before the key was pressed; "Toggle mute" and then a click leave it muted; a click and then "Toggle mute" are two changes, as spec 006 says; an "Unmute" from before Voicemeeter was closed does nothing when it is back; the icon changes only when Voicemeeter reports it; the hidden window opens by itself if the application's own icon is missing while a mic tray's is there; a change that Voicemeeter ignores leads to one notification; without a connection nothing is written, also not later; the tray is told only when something has changed; without a complete mic tray nothing is sent to it (depends on T011)
- [X] T013 [US1] Connect settings, mixer and tray in `src/app.rs` as in `plan.md`, The way of a change (depends on T012)
- [X] T014 [US1] Write tests in a new `src/mics_page.rs`, named in `src/main.rs`: the empty page; "Add mic tray"; a line without links; lines with icon, names and state that follow Voicemeeter; "Delete"; a refused saving; all of it with the keyboard and with names for a screen reader (depends on T013)
- [X] T015 [US1] Write the page in `src/mics_page.rs` with the texts of `contracts/external-interfaces.md`, and put "Mic Tray" below "Hotkeys" in the side bar in `src/app.rs`, with the question about unsaved effects as for the other pages (depends on T014)
- [X] T016 [US1] Turn the grid in `src/hotkeys_page.rs` into a function that does not know hotkeys. Its tests stay unchanged and pass (depends on T015)
- [X] T017 [US1] REVIEWER FIRST: Write tests in a new `src/mic_window.rs`, named in `src/main.rs`, and in `src/app.rs`: "Add mic tray" and "Edit" open the window; "Edit" on another one shows that one in the same window; links are added and taken away with the grid and work at once; the heading with its names, state, "Mute" and "Unmute", which carry the stamp they were drawn with and do nothing after a change of the links or a lost connection; the note about cells; the window closes when its mic tray is deleted and when the main window is hidden (depends on T016)
- [X] T018 [US1] Write the window in `src/mic_window.rs` with heading and links, and open it from `src/app.rs` as the settings window is opened (depends on T017)
- [X] T019 [US1] ASK FIRST: agree on the strips and the cell, write down their state, and go through steps 1 to 7 and 14 of `specs/007-mic-tray-page/quickstart.md` and steps 1, 2 and 13 of `specs/004-system-tray/quickstart.md` with the user. Note the messages and count the clicks in the log. If Windows reports them differently from `research.md` 7, correct that and T010 first. Give the strips and the cell their state back. Write the outcome into a part "Results" of `quickstart.md` (depends on T018). Done on 2027-01-02; what was put off is in `docs/todo.md`

**Checkpoint**: Icons that show and change the mute. This can be used already.

---

## Phase 4: User Story 3 - See the State Over Every Window (Priority: P1)

**Goal**: The overlay, as in MicTray.

**Independent Test**: Switch the overlay on, drag it to another screen, change its size, restart the application, and see it in the same place and size,
changing with the mute.

*Before User Story 2, because that story puts the settings of the overlay into the window.*

- [x] T020 [P] [US3] Write tests in a new `src/overlay.rs`, named in `src/main.rs`, for "Where an overlay may be" in `data-model.md`: two screens beside each other, at different heights, left of the main one, and one that goes away and comes back; dragging and the corner from 60% to 300%; several overlays without a place; "Bring overlay here" (depends on T019)
- [x] T021 [P] [US3] Write tests in `src/mic_art.rs` for the picture of an overlay: as large as in MicTray with one mic tray; the name as soon as a second one is linked, also if only one overlay is on; the texts of `contracts/external-interfaces.md`, The overlay; a long name and one in Chinese letters are cut or shown within the edges; the corners are transparent (depends on T019)
- [x] T022 [US3] Write the picture of an overlay in `src/mic_art.rs` (depends on T021)
- [x] T023 [US3] Write the places and the window in `src/overlay.rs` as in `plan.md`, Overlay, with `Mic.size` and `Mic.place` as defined in `data-model.md`, on a thread of its own that never calls the taskbar (depends on T020, T022)
- [x] T024 [US3] Write tests in `src/overlay.rs`, `src/tray.rs` and `src/app.rs`: the overlay shows a new state while a call for an icon waits; a refused picture hides the overlay and is tried again with the state of that moment; the entries of the overlay in the menu, in order, with ticks, grey ones and the change each one sends; an overlay over the taskbar is raised only if the taskbar is above it; dragging and "Bring overlay here" are saved once, at their end; a failed saving is told and the overlay goes back; the overlay is there while the window is hidden (depends on T023)
- [x] T025 [US3] Connect the overlay's changes in `src/overlay.rs`, `src/tray.rs`, `src/mics.rs` and `src/app.rs` (depends on T024)

**Checkpoint**: Icon and overlay. The overlay is set from the menu and with the mouse; the window follows in the next phase.

---

## Phase 5: User Story 2 - Set Up Each Mic Tray in Its Own Window (Priority: P1)

**Goal**: The window offers what the menu offers, and both always agree.

**Independent Test**: Add two mic trays, click "Edit" on the second, link it to another strip and change its overlay size, and see only its icon and overlay
change, and the new size in its tray menu.

- [x] T026 [US2] Write tests in `src/mic_window.rs`: the settings of the overlay in the order and with the texts of `contracts/external-interfaces.md`, The window; each change works at once, for this mic tray only, and the menu shows it; a change from the menu or by dragging is shown in the open window; a refused saving shows the reason and leaves the setting; no hotkey is offered; all of it with the keyboard and with names for a screen reader (depends on T025)
- [x] T027 [US2] Write the part "Overlay" of the window in `src/mic_window.rs` (depends on T026)

**Checkpoint**: The three stories with priority 1 work.

---

## Phase 6: User Story 4 - Hear the Change (Priority: P2)

**Goal**: One sound for muted, one for live, and never one too many.

**Independent Test**: Switch the sounds on and mute the strip in Voicemeeter: the mute sound is heard once. Start the application again: nothing is heard.

- [x] T028 [P] [US4] Write tests in `src/mics.rs` for every row of "When a sound is played" in `data-model.md`, with "Push to talk" muting right after the start, which is silent, and a press of its key 400 ms later, which is heard; sounds switched on later; links that change; two mic trays that change in the same step, heard once, and 90 ms apart, heard twice; 1000 random changes, each with exactly the one sound that belongs to it (depends on T027)
- [x] T029 [P] [US4] Write tests in a new `src/sounds.rs`, named in `src/main.rs`: the accepted WAV files of `contracts/external-interfaces.md`, Accepted files, with other parts before and after the sound; refused are other files, compressed, cut off, empty and too long ones, and wrong sizes in the file, without a crash; the two built-in tones differ and are not louder than half of the full level (depends on T027)
- [x] T030 [US4] Write the rules in `src/mics.rs` (depends on T028)
- [x] T031 [US4] Write WAV files, tones and the thread in `src/sounds.rs` as in `plan.md`, Sounds, behind a trait with a stand-in. A missing chosen device plays nothing. Add a `live_*` test that opens the default output without starting it (depends on T029)
- [x] T032 [US4] Write tests in `src/app.rs`, `src/tray.rs` and `src/mic_window.rs`: a mute by hotkey, in Voicemeeter and from the icon is heard once; the same sound of two mic trays at once is heard once; "Test sounds" mutes nothing; choosing, missing and returning outputs, with the names from `src/sources.rs`; the entries of the sounds in the menu, in order; menu and window show the same; the log lines of the contract for each change, also for one made in Voicemeeter (depends on T030, T031)
- [x] T033 [US4] REVIEWER FIRST: Write tests in `src/mics.rs` for chosen files, in a folder of their own: two that are chosen at the same time get two names; a name that is taken, also in other letter cases, is skipped; a file of the user's stays byte for byte, whatever its name; no file is deleted after another choice, after the mic tray was deleted, and after a failed saving, which leaves the settings as they were; a result for a mic tray that is gone goes to no other one (depends on T030)
- [x] T034 [US4] Write the copying of chosen files in `src/mics.rs`, with `Mic.live_sound` and `Mic.muted_sound` as defined in `data-model.md` (depends on T033)
- [x] T035 [US4] Connect the sounds in `src/app.rs`, the menu in `src/tray.rs`, and the part "Sounds" of the window in `src/mic_window.rs`, with `Mic.output` as defined in `data-model.md` (depends on T032, T034)

---

## Phase 7: User Story 5 - Make the Icons Look Different (Priority: P2)

**Goal**: Colours and pictures, for live and muted.

**Independent Test**: Choose another colour for muted and a picture for live, and see both in the tray, in the list and in the overlay.

- [X] T036 [US5] Write tests in `src/mic_art.rs`: PNG, ICO, JPEG and BMP become 64 by 64 pixels, keep their proportions and transparency; refused are other files, damaged ones and too large ones; a missing picture gives the first colour (depends on T035)
- [X] T037 [US5] Write the reading of pictures in `src/mic_art.rs`; the copies are kept as the sounds are in T034 (depends on T036)
- [X] T038 [US5] Write tests in `src/app.rs`, `src/tray.rs` and `src/mic_window.rs`: a new colour or picture is on the icon, in the list, in the menu and on the overlay at once; the entries of the looks in the menu, in order; a refused file shows the reason and leaves the look; closing a dialog changes nothing, and neither does a colour or picture that is chosen after its mic tray was deleted (depends on T037)
- [X] T039 [US5] Write the looks in the menu in `src/tray.rs`, with the colour dialog on a thread of its own, and the part "Look" of the window in `src/mic_window.rs`, with `Mic.live` and `Mic.muted` as defined in `data-model.md` (depends on T038)
- [X] T040 [US5] ASK FIRST: build the release version, agree on the strips and the cell, write down their state, and go through steps 1, 3 and 8 to 19 of `specs/007-mic-tray-page/quickstart.md` with the user. The script of step 18 is not kept in the repository; its numbers are. Give everything its state back and write the outcome into Results (depends on T039). Done on 2027-01-02 by a script and by the user; what was put off is in `docs/todo.md`

**Checkpoint**: All five stories work.

---

## Phase 8: Polish

- [X] T041 [P] Bring the earlier documents into line: the page in the side bar in `specs/001-mixer-page/spec.md`; `mics`, the folder and the log lines in `specs/001-mixer-page/contracts/settings-and-log.md`; FR-001, FR-002 and the assumption about MicTray in `specs/004-system-tray/spec.md` (depends on T040)
- [X] T042 [P] In `docs/todo.md`, mark items 2 and 5 as done, take out what is settled about MicTray, and bring "Now" up to date (depends on T040)
- [X] T043 Run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` once more (depends on T001 to T042)
- [X] T044 Refresh the knowledge graph in `graphify-out/` (depends on T043)

---

## Dependencies & Execution Order

```text
Setup → Foundational → US1 → first check → US3 → US2 → US4 → US5 → second check → Polish
```

- **US1** makes the page, the window with its links, and the way of a change, which all others use.
- **US3** comes before **US2**, because the window then has something to set. The links, which the window needs most, are in US1.
- **US4** and **US5** could change places, except that US5 uses the copying of files from US4.
- The stories are done one after another, because they change `src/tray.rs`, `src/app.rs` and `src/mic_window.rs`.

### What Can Run at the Same Time

- T006 and T007 (`src/mics.rs`) beside T008 and T009 (`src/mic_art.rs`)
- T020 (`src/overlay.rs`) beside T021 and T022 (`src/mic_art.rs`)
- T028 and T030 (`src/mics.rs`) beside T029 and T031 (`src/sounds.rs`)
- T041 and T042

```text
Example, after T027:
  T028, T030 src/mics.rs    T029, T031 src/sounds.rs
```

---

## Implementation Strategy

1. **First version (MVP)**: Phases 1 to 3. Icons that show and change the mute, set up on the page. First check with the user.
2. **Next**: Overlay and the rest of the window, then sounds and looks.
3. **Last**: The second check and Polish.

The user is needed for T019 and T040. After the `/speckit-implement` run, refresh the knowledge graph; the project's hook asks for
this. Commit only when the user asks.

## Requirement Coverage

| Requirement | Tasks |
|---|---|
| FR-001 | T015 |
| FR-002 | T014, T015 |
| FR-003 | T002, T003, T014, T016 to T018 |
| FR-004 | T017, T018, T026, T027, T035, T039 |
| FR-005 | T002, T014, T024, T026, T032, T038 |
| FR-006 | T010, T014, T017, T026, T040 |
| FR-007 | T004, T005, T008 to T011, T019 |
| FR-008 | T004, T005, T012, T013 |
| FR-009 | T010, T011 |
| FR-010 | T010, T011, T024, T032, T038, T039 |
| FR-011 | T006, T007, T010, T012, T019 |
| FR-012 | T006, T007, T012, T013, T019 |
| FR-013 | T021, T022, T040 |
| FR-014 | T023, T040 |
| FR-015 | T020, T023 to T027, T040 |
| FR-016 | T020, T023 to T025, T040 |
| FR-017 | T028, T030, T032, T035 |
| FR-018 | T028, T030, T040 |
| FR-019 | T029, T031 to T035 |
| FR-020 | T031, T032, T035, T040 |
| FR-021 | T032, T035 |
| FR-022 | T036 to T039 |
| FR-023 | T033, T034, T037, T040 |
| FR-024 | T002, T003, T033, T034 |
| FR-025 | T012, T040 |
| SC-001 | T008, T009, T021, T022, T040 |
| SC-002 | T032, T035, T040 |
| SC-003 | T028, T040 |
| SC-004 | T002, T040 |
| SC-005 | T019 |
| SC-006 | T040 |
| SC-007 | T019 |
| Constitution I and V, tests for writes | T004, T006, T010, T012 |
| Knowledge graph (constitution) | T044 |
