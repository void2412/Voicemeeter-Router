---

description: "Task list for the settings window"
---

# Tasks: Settings Window

**Input**: Design documents from `specs/005-settings-window/`

**Prerequisites**: [plan.md](./plan.md), [spec.md](./spec.md), [research.md](./research.md),
[data-model.md](./data-model.md), [contracts/](./contracts/), [quickstart.md](./quickstart.md)

**Tests**: Included, because constitution Principle V requires them. Each test task comes before the code
it checks and must fail first. Tests sit in the file they test and use the existing fakes.

**Organization**: One phase for each user story, by priority.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Can be done at the same time as other [P] tasks next to it (different files, nothing missing)
- **[Story]**: The user story it belongs to
- **ASK FIRST**: Changes something in Windows. Get the user's OK right before running it. Windows appear on their screen only while
  they do not play a game

---

## Phase 1: Setup

- [X] T001 On branch `005-settings-window`, confirm that `cargo test` and `cargo clippy --all-targets -- -D warnings` pass before anything is changed, so that later failures belong to this feature

---

## Phase 2: Foundational

**Purpose**: Lets the tests of the window change "Start with Windows" without touching Windows' real list

- [X] T002 In `src/startup.rs`, let the tests of other files use the registry key that a test makes for itself and deletes, also several tests at once (`research.md` 7). Add a test that a refused change gives a reason and leaves the setting as it was

**Checkpoint**: The application behaves as before.

---

## Phase 3: User Story 1 - Find the Settings in One Place (Priority: P1) 🎯 MVP

**Goal**: "Settings" in the side bar opens a window with "Start with Windows" and hardware acceleration.

**Independent Test**: Open the settings, switch "Start with Windows" on, open the tray menu and see the tick. Untick it there and see the
switch go off.

- [X] T003 [US1] Write tests in a new `src/settings_window.rs`, named in `src/main.rs`: both switches show what is stored and have the names of `contracts/external-interfaces.md`; a click changes it at once; a change that Windows or the settings file refuses shows the reason, also for a screen reader, and leaves the switch; a change from elsewhere is seen when the window comes to the front; Tab, Space and Escape work right after opening (depends on T002)
- [X] T004 [US1] Write the window in `src/settings_window.rs` as in `plan.md`, The window, with "Start with Windows": `SettingsWindow.startup` and `SettingsWindow.error` as defined in `data-model.md`, and the texts of `contracts/external-interfaces.md` (depends on T003)
- [X] T005 [US1] Move the switch for hardware acceleration from `src/app.rs` to `src/settings_window.rs`, with `Settings.hardware_acceleration` as defined in `data-model.md` and the log line; delete `Shell::acceleration` and move its test (depends on T004)
- [X] T006 [US1] Write tests in `src/app.rs`: "Settings" opens one window, and a second click, also while it is still opening, opens no other; the page and unsaved changes on the Sound Fx page stay; the window closes when × hides the main window; hardware acceleration is not in the side bar; opening it and changing a setting writes nothing to the fakes (depends on T005)
- [X] T007 [US1] In `src/app.rs`, put "Settings" where that switch was and open the window or bring it to the front (depends on T006)
- [X] T008 [US1] In `src/tray.rs`, send the new `Event::Startup` after the menu has changed "Start with Windows"; in `src/app.rs`, let an open settings window read again, as in `plan.md`, Start with Windows. Without the window the event does nothing. Test first what `src/app.rs` does; that the menu sends it is seen in step 2 of `quickstart.md` (depends on T007)

**Checkpoint**: The window works with two switches. × hides as before.

---

## Phase 4: User Story 2 - Choose What × Does (Priority: P1)

**Goal**: With "Keep running in the tray" off, × ends the application.

**Independent Test**: Switch it off, click ×, and confirm that the icon and the application are gone. Start it, switch it on, click ×, and
confirm that the icon stays.

- [X] T009 [P] [US2] Extend `src/settings.rs`, test first, with `Settings.keep_in_tray` as defined in `data-model.md`: a file without it still loads; off is kept; another value than true or false is refused with the name of the entry
- [X] T010 [US2] Write tests in `src/app.rs` for every row of "What × does" in `data-model.md`: also from a minimised window, with "Cancel", with an effect change that has begun, without the notification when × ends the application, and with a change of the setting that counts for the next × (depends on T009)
- [X] T011 [US2] In `src/app.rs`, let `may_close` ask the setting and share one function with `exit`, as in `plan.md`, What × does, with the log line `exit with ×` (depends on T010)
- [X] T012 [US2] Add the switch "Keep running in the tray" to `src/settings_window.rs`, test first, with its line, its log line and the same handling of a refused change (depends on T004, T009)

**Checkpoint**: × does what the user chose. Without a choice it hides as before.

---

## Phase 5: User Story 3 - Switch Hardware Acceleration (Priority: P2)

**Goal**: The window says how to apply a change.

**Independent Test**: Switch it off, read the text, exit from the tray menu, start the application, and confirm that it is off and the
text is gone.

- [X] T013 [US3] Write tests in `src/settings_window.rs`: the text is there only while the choice differs from what this run draws with, also when the window is closed and opened again, and what this run draws with does not change (depends on T005)
- [X] T014 [US3] Show the text of `contracts/external-interfaces.md` in `src/settings_window.rs`, with `SettingsWindow.running` as defined in `data-model.md`, given by `src/app.rs` when the window opens (depends on T013)

**Checkpoint**: All three stories work.

---

## Phase 6: Polish

- [X] T015 [P] In `src/properties.rs`, make a switch of the tick box "Keep all names in Windows the same as in Voicemeeter" (FR-011), with the same name and place in the order of Tab; its tests go on with the switch. Confirm that `src/` has no `Checkbox` left
- [X] T016 [P] Bring the earlier documents into line: what × does in `specs/001-mixer-page/spec.md` and `specs/004-system-tray/spec.md` (Decisions, FR-005, Not in This Feature) and `specs/004-system-tray/data-model.md`; unsaved changes and × in `specs/003-sound-fx-page/spec.md` and `specs/003-sound-fx-page/plan.md`; `keep_in_tray` in `specs/001-mixer-page/contracts/settings-and-log.md`
- [X] T017 [P] In `docs/todo.md`, mark item 4 as done and bring "Now" and the suggested order up to date
- [X] T018 Run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test`, and build the release version (depends on T001 to T017)
- [ ] T019 Copy the settings file, close the running application and start the new version, which the user allowed on 2027-01-01. Go through steps 1 to 10 of `specs/005-settings-window/quickstart.md` with the user; ASK FIRST for steps 2 to 4, which change Windows' list of startup apps. At the end "Start with Windows" is as the user wants it (depends on T018)
- [X] T020 Write the outcome of every step into Results in `specs/005-settings-window/quickstart.md`, also of steps that were not run (depends on T019)
- [X] T021 Refresh the knowledge graph in `graphify-out/` (depends on T020)

---

## Dependencies & Execution Order

```text
T001 → T002 → US1 ──┬→ US2 ──┬→ Polish
                    └→ US3 ──┘
```

- **US1** makes the window that the other two add to.
- **US2** needs the window only for its switch (T012). × itself could be built before.
- **US3** needs the moved switch (T005).
- `src/app.rs` and `src/settings_window.rs` are used by every story, so the stories are done one after another.

### What Can Run at the Same Time

- T009 (`src/settings.rs`) beside US1
- T015, T016 and T017 beside each other, and T015 beside every story

```text
Example, after T002:
  T003, T004 src/settings_window.rs    T009 src/settings.rs    T015 src/properties.rs
```

---

## Implementation Strategy

1. **First version (MVP)**: Phases 1 to 3. The settings are in one place.
2. **Next**: US2, the choice the user asked for, then US3 and Polish.

There is one check with the user, T019, after everything is built. Before that nothing appears on their screen.

After the `/speckit-implement` run, refresh the knowledge graph; the project's hook asks for this. Commit only when the user asks.

## Requirement Coverage

| Requirement | Tasks |
|---|---|
| FR-001 | T006, T007, T019 |
| FR-002 | T004, T005, T012 |
| FR-003 | T003 to T005, T012 |
| FR-004 | T003 to T005, T012 |
| FR-005 | T003, T004, T019 |
| FR-006 | T003, T004, T008, T019 |
| FR-007 | T010, T011, T019 |
| FR-008 | T009 to T011 |
| FR-009 | T013, T014, T019 |
| FR-010 | T005, T006 |
| FR-011 | T015, T019 |
| FR-012 | T006 |
| SC-001 | T007, T019 |
| SC-002 | T003, T009, T019 |
| SC-003 | T010, T019 |
| SC-004 | T009, T010 |
| SC-005 | T015 |
| Knowledge graph (constitution) | T021 |
