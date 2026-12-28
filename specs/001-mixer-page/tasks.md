---

description: "Task list for the Mixer page"
---

# Tasks: Mixer Page

**Input**: Design documents from `specs/001-mixer-page/`

**Prerequisites**: [plan.md](./plan.md), [spec.md](./spec.md), [research.md](./research.md),
[data-model.md](./data-model.md), [contracts/](./contracts/), [quickstart.md](./quickstart.md)

**Tests**: Included, because constitution Principle V requires them. Each test task comes before the code
it checks and must fail first. Tests sit in the file they test and use the fakes.

**Organization**: One phase for each user story, in the order of the spec.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Can be done at the same time as other [P] tasks next to it (different files, nothing missing)
- **[Story]**: The user story it belongs to
- **ASK FIRST**: Changes something real on the user's computer. Get the user's OK right before running it

---

## Phase 1: Setup

- [X] T001 Create the package: `Cargo.toml` (edition 2024, dependencies from plan.md; `gpui-kit` =1.2.0 with `default-features = false` and features `gpui-pre`, `component`, `assets`; the same crate with `test-support` for development), `.cargo/config.toml` (static C runtime), `src/main.rs` that opens an empty window, and `target/` in `.gitignore`. Keep `Cargo.lock` in git. `cargo build`, `cargo test` and `cargo clippy -- -D warnings` must pass

---

## Phase 2: Foundational

**Purpose**: What every story needs, and the two checks that could change the design

- [X] T002 [P] Write `src/logfile.rs` with tests: line format, local time and 1 MB renewal, at start and while running, from `contracts/settings-and-log.md`
- [X] T003 [P] Write `src/settings.rs` with tests: load and save as in `contracts/settings-and-log.md`, for `Settings.words.strip`, `Settings.words.bus` and `Settings.windows_rename` in `data-model.md`. Tests cover a missing file, each kind of wrong entry being named, and a failed load never overwriting the file
- [X] T004 [P] Write the `Remote` interface and its fake in `src/remote.rs`, with only the operations listed in `contracts/external-interfaces.md`. The fake holds parameters, records writes, and can refuse a write, ignore a write, shorten a name, run a `FadeTo` over time, refuse the login, disconnect and report another edition. Tests pass in the time, so none of them waits
- [X] T005 [P] Write the `DeviceNames` interface and its fake in `src/device_names.rs`: list devices (`Virtual device.pin`, `Virtual device.id`, `Virtual device.name` in `data-model.md`) rename one by id, and report changed audio devices. The fake can refuse a rename, leave devices out and report a change
- [X] T006 Write the real `Remote` in `src/remote.rs`: find the folder through the registry, load `VoicemeeterRemote64.dll`, log in once, log out at the end, allow the device list to be read from a second thread, and turn result codes into the errors of `contracts/external-interfaces.md` (depends on T004)
- [X] T007 [P] Write the real `DeviceNames` in `src/device_names.rs`: find devices by driver path and pin, ignore all others, read and write the name through `IPropertyStore` as in `research.md` 7 and 8, and pass on Windows' device notifications. Test the driver path parsing, including paths of physical devices and of VB-CABLE (depends on T005)
- [X] T008 **ASK FIRST** Add and run an ignored test in `src/remote.rs` that changes one `Strip[i].GainLayer[j]` of an unused strip by 1 dB, checks that the other 7 and `Strip[i].Gain` behave as in `research.md` 5, and restores the old value even if it fails. Record the result in `specs/001-mixer-page/research.md`. If the others move, add `Option.SliderMode` to `contracts/external-interfaces.md` before using the fallback in `plan.md` (depends on T006)
- [X] T009 **ASK FIRST** Add and run an ignored test in `src/device_names.rs`, as a normal user, that renames one virtual device the user picks, reads the name back, and restores the old name even if it fails. Pause so the user can see the name in the Windows sound settings. Record the result in `specs/001-mixer-page/research.md`. If refused, build the fallback from `plan.md` in the same file and repeat (depends on T007)

**Checkpoint**: Both open design questions are answered. If T008 or T009 disproves a decision, update `plan.md` before going on.

---

## Phase 3: User Story 1 - See the whole mixer at a glance (Priority: P1) 🎯 MVP

**Goal**: A window that shows all of Voicemeeter's strips, buses and sends, and follows changes. It cannot
change anything yet.

**Independent Test**: Compare the grid with Voicemeeter's window: names, order and all 64 sends match, and a
change made there appears within 1 second.

### Tests for User Story 1

- [X] T010 [US1] Write tests in `src/mixer.rs`: every value of a filled fake is read into the right place; empty names; positions of all strips and buses; overall level; an output device of each of the four kinds is available while listed and unavailable once it is not; every change between the states in `data-model.md` Connection, including a failed read; and no writes at start, on reconnect or at exit

### Implementation for User Story 1

- [X] T011 [US1] Write reading in `src/mixer.rs`: `Mixer.strips`, `Mixer.buses`, `Mixer.outputs`; `Strip.name`, `Strip.mute`, `Strip.sends`, `Strip.levels` and the overall level; `Bus.name`, `Bus.mute`, `Bus.level`, `Bus.device`; `Output device.name` and `Output device.kind`; and the Connection states, all as defined in `data-model.md` (depends on T010)
- [X] T012 [US1] Write `src/app.rs`: title bar, sidebar with Mixer selected and Audio Flow, Audio Map and Sound Fx visible but not selectable, the 20 ms reading loop with its warning for slow steps, the background reading of `Mixer.outputs` at start and after device notifications, with the timing in `data-model.md`, and a message in place of the grid for each state other than Connected (depends on T011)
- [X] T013 [US1] Write `src/mixer_page.rs`: headings with name, position, mute state, overall level and the A1-A5 device; cells with an on/off mark that does not rely on colour alone, and the level in dB; general words taken from the settings (depends on T011)
- [X] T014 [US1] In `src/mixer_page.rs`, keep headings in place while cells scroll, and shorten long names while showing the full name on hover and keyboard focus and keeping the position visible
- [X] T015 [US1] Connect everything in `src/main.rs`: log file, settings, real `Remote`, dark theme, logout at exit, and a window naming the problem when the settings file is wrong (depends on T012, T014)
- [X] T016 [US1] Write page tests in `src/mixer_page.rs` and `src/app.rs` in a headless window: 8 x 8 cells in order, a change in the fake appears, and the grid gives way to the message and returns
- [ ] T017 [US1] Run steps 1, 2, 6, 12 and 14 of `specs/001-mixer-page/quickstart.md` with real Voicemeeter. The user makes the changes in Voicemeeter's window

**Checkpoint**: A useful read-only version that cannot change any sound.

---

## Phase 4: User Story 2 - Route and balance from the grid (Priority: P2)

**Goal**: Cell buttons and faders work.

**Independent Test**: Use one cell's button and fader. Only that send and that level change in Voicemeeter.

### Tests for User Story 2

- [X] T018 [US2] Write tests in `src/mixer.rs`: `Pending change.target` limits; per-bus fade steps up and down across the full range; retargeting during a fade; the target is shown while a change is pending, and the reported value afterwards; a send changed elsewhere right after a click ends up showing Voicemeeter's state; a send never writes a level and a level never writes a send; other cells untouched; refused, ignored and unconfirmed writes end in an error and the reported value; losing the connection drops everything pending; one log line for each write

### Implementation for User Story 2

- [X] T019 [US2] Write changes in `src/mixer.rs`: one clamping function used by every level write, one write function that logs `parameter: old → new`, and `Pending change.target` with its states, step size and time limits as defined in `data-model.md` Pending change. Cover sends and per-bus levels (depends on T018 and the result of T008)
- [X] T020 [US2] Make cells work in `src/mixer_page.rs`: button and fader with labels for screen readers, showing the target while a change is pending, and errors shown as a notification (depends on T019)
- [X] T021 [US2] Write page tests in `src/mixer_page.rs`: click, drag and keyboard on one cell write exactly the intended parameter; a failed write shows an error and returns the control
- [ ] T022 [US2] **ASK FIRST** Run steps 3, 4, 17 and 19 of `specs/001-mixer-page/quickstart.md` on an unused strip and bus, with speakers turned down

**Checkpoint**: Stories 1 and 2 work. The page can replace Voicemeeter's routing buttons.

---

## Phase 5: User Story 3 - Control a whole strip or bus from its heading (Priority: P3)

**Goal**: Mute, overall level and output device work from the headings.

**Independent Test**: Use each heading control on one strip and one bus and see the same change in Voicemeeter.

### Tests for User Story 3

- [ ] T023 [US3] Write tests in `src/mixer.rs`: the faders of a strip and its cells do not move each other and add up to what Voicemeeter reports; a bus change of exactly 6 dB writes `Gain` and a larger one writes `FadeTo` once; every new target during a running fade is a `FadeTo`; an output device is confirmed within its own time limit; bus levels leave cells alone; unmuting and choosing a device write no level; the device list offers what `contracts/external-interfaces.md` allows for A1 and A2-A5, and nothing for B1-B3

### Implementation for User Story 3

- [ ] T024 [US3] Write `Strip.mute`, `Bus.mute`, the strip's overall level, `Bus.level` with `FadeTo` also while a fade runs, and `Bus.device` with the choices from `Mixer.outputs` in `src/mixer.rs`, as defined in `data-model.md`, including its time limits, and `plan.md` Levels (depends on T019, T023)
- [ ] T025 [US3] Make headings work in `src/mixer_page.rs`: mute, overall fader, and on A1-A5 a device list with "None" and an "unavailable" mark (depends on T024)
- [ ] T026 [US3] Write page tests in `src/mixer_page.rs`: each heading control by mouse and keyboard writes only what it should
- [ ] T027 [US3] **ASK FIRST** Run steps 5, 7, 8, 15, 16 and 19 of `specs/001-mixer-page/quickstart.md` on an unused strip and bus, with speakers turned down. Note how long the device change took; if it is near the 5 second limit, raise the limit in `data-model.md`

**Checkpoint**: All everyday mixer controls work.

---

## Phase 6: User Story 4 - Rename a strip or bus everywhere (Priority: P4)

**Goal**: One rename changes the name on the page, in Voicemeeter and in Windows.

**Independent Test**: Rename one virtual strip and check all three places.

### Tests for User Story 4

- [ ] T028 [US4] Write tests in `src/mixer.rs`: Windows is renamed only after Voicemeeter reports the name, and gets the reported name even if it was shortened; the right pin for all 16 positions, also after an earlier rename; clearing restores the original name; a refused Windows rename keeps the Voicemeeter name and gives the reason; a missing device is not an error; "Voicemeeter only" never writes to Windows, also not when clearing, and shows no difference; no Windows write while the choice is still "ask"; differing names offer but never apply a name by themselves; equal names give a warning

### Implementation for User Story 4

- [ ] T029 [US4] Write renaming in `src/mixer.rs`: the `Virtual device.original name` table, pin mapping and wanted name from `data-model.md` and `contracts/external-interfaces.md`, with each Windows rename logged (depends on T019, T028)
- [ ] T030 [US4] In `src/app.rs`, read Windows device names in the background reading from T012 and run renames there, so the window never waits for Windows (depends on T029 and the result of T009)
- [ ] T031 [US4] Write renaming in `src/mixer_page.rs`: edit the name in the heading, the warning before the first Windows rename (by renaming, clearing or "Apply to Windows") with the choice "both" or "Voicemeeter only" saved through `src/settings.rs`, the warning about equal names, "Apply to Windows", and errors (depends on T030)
- [ ] T032 [US4] Write page tests in `src/mixer_page.rs`: rename, clear and apply by mouse and keyboard; the warning comes before the first Windows rename for each of the three, and only once; cancelling it, or failing to save the choice, changes nothing
- [ ] T033 [US4] **ASK FIRST** Run steps 9, 10, 11 and 19 of `specs/001-mixer-page/quickstart.md`

**Checkpoint**: Names match everywhere.

---

## Phase 7: User Story 5 - Change the general words (Priority: P5)

**Goal**: "Strip" and "Bus" can be replaced.

**Independent Test**: Change both words, restart, and look for the old words on the page.

### Tests for User Story 5

- [ ] T034 [US5] Write page tests in `src/words_dialog.rs`: changed words replace every default word on the page; an empty word gives the default; "Restore defaults" works; the choice between "both" and "Voicemeeter only" is saved; a failed save is shown and keeps the old words

### Implementation for User Story 5

- [ ] T035 [US5] Write `src/words_dialog.rs`: fields for `Settings.words.strip` and `Settings.words.bus`, the `Settings.windows_rename` choice (all in `data-model.md`), "Restore defaults", and saving through `src/settings.rs`. Open it from a button in the title bar in `src/app.rs` (depends on T034)
- [ ] T036 [US5] Run step 13 of `specs/001-mixer-page/quickstart.md`

**Checkpoint**: All stories are done.

---

## Phase 8: Polish

- [ ] T037 Check that every control in `src/app.rs`, `src/mixer_page.rs` and `src/words_dialog.rs` can be reached with Tab in a sensible order, shows its focus, and has a label for screen readers. Fix what is missing
- [ ] T038 Run `cargo test`, `cargo clippy -- -D warnings` and `cargo build --release`. Confirm that `target/release/` holds one executable that needs only Windows' own DLLs
- [ ] T039 **ASK FIRST** Run all 19 steps of `specs/001-mixer-page/quickstart.md` with the release build, including the log check, and record the results there

---

## Dependencies & Execution Order

```text
T001 → Phase 2 → US1 → US2 → US3
                       └───→ US4
                 US1 ─────→ US5
                            all → Polish
```

- **US1** needs T002-T004 and T006. It can start while T008 and T009 wait for the user's OK.
- **US2** needs US1 and the result of T008.
- **US3** needs US2's changing and fading code (T019).
- **US4** needs US2's write and error code (T019) and the result of T009. It does not need US3.
- **US5** needs only US1. The rename choice it offers has an effect once US4 is done.
- The stories share `src/mixer.rs` and `src/mixer_page.rs`, so they are done one after another.

### What Can Run at the Same Time

- After T001: T002, T003, T004 and T005
- After those: T006 and T007
- US5 beside US2, US3 or US4, apart from small changes in `src/app.rs`

```text
Example, after T001:
  T002 src/logfile.rs    T003 src/settings.rs    T004 src/remote.rs    T005 src/device_names.rs
```

---

## Implementation Strategy

1. **First version (MVP)**: Phases 1, 2 and 3. The application only reads, so it is safe to try on a working setup.
2. **Usable mixer**: add US2 and US3. Audio Flow (spec 002) can build on this.
3. **Names and words**: add US4 and US5, then Polish.

Stop at each checkpoint and let the user try it. After each `/speckit-implement` run, refresh the knowledge
graph; the project's hook asks for this. Commit only when the user asks.

## Requirement Coverage

| Requirement | Tasks |
|---|---|
| FR-001 to FR-003 | T012 |
| FR-004, FR-005 | T011, T013, T014 |
| FR-006, FR-007 | T013, T018-T021 |
| FR-008 | T013, T023-T026 |
| FR-009 | T021, T026, T032, T034, T037 |
| FR-010, FR-014 | T004, T006, T010-T012, T016-T018, T030 |
| FR-011, FR-013, FR-015 | T002, T018-T020, T023, T024, T029 |
| FR-012 | T010, T017, T028 |
| FR-016 to FR-022 | T007, T009, T028-T033 |
| FR-023, FR-024 | T003, T034-T036 |
| SC-001, SC-002, SC-004, SC-006 | T010, T016, T017 |
| SC-003, SC-005 | T021, T022, T026, T027 |
| SC-007 | T034, T036 |
| SC-008, SC-009 | T007, T028, T033 |
| Performance goal in plan.md | T012, T022 |
