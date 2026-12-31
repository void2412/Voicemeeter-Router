---

description: "Task list for the system tray"
---

# Tasks: System Tray

**Input**: Design documents from `specs/004-system-tray/`

**Prerequisites**: [plan.md](./plan.md), [spec.md](./spec.md), [research.md](./research.md),
[data-model.md](./data-model.md), [contracts/](./contracts/), [quickstart.md](./quickstart.md)

**Tests**: Included, because constitution Principle V requires them. Each test task comes before the code
it checks and must fail first. Tests sit in the file they test and use the existing fakes.

**Organization**: One phase for each user story, by priority.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Can be done at the same time as other [P] tasks next to it (different files, nothing missing)
- **[Story]**: The user story it belongs to
- **ASK FIRST**: Shows windows on the user's screen, closes their running application, or changes something in Windows or
  Voicemeeter. Get the user's OK right before running it, and never while they play a game

---

## Phase 1: Setup

- [X] T001 On branch `004-system-tray`, confirm that `cargo test` and `cargo clippy --all-targets -- -D warnings` pass before anything is changed, so that later failures belong to this feature
- [X] T002 In `Cargo.toml`, add the `windows` feature `Win32_UI_Shell`, the dependency `raw-window-handle` 0.6 and the build dependency `embed-resource` 3. Confirm that `Cargo.lock` gets no new package
- [X] T003 [P] Make `assets/icon.ico` and `assets/icon-off.ico` from the picture in `tray-icon-proposal.png`, with the sizes of `research.md` 8
- [X] T004 Write `assets/app.rc` and `build.rs`, which put both icons into the executable; `icon.ico` gets number 1, which the UI library uses for the window. Confirm in the built file, without starting it, that both icons and what the UI library puts there are present (risk 3 of `plan.md`, which also names the way out) (depends on T002, T003)

---

## Phase 2: Foundational

**Purpose**: The icon, and hiding and showing a real window. Every story needs both

- [X] T005 Write in a new `src/tray.rs`, named in `src/main.rs`, what the application needs from the tray, with a stand-in for tests, as `src/remote.rs` does it for Voicemeeter: whether the icon is there (`Icon.added` in `data-model.md`), its look, a notification, hiding and showing the main window, and the events "open" and "exit"
- [X] T006 Write the real icon in `src/tray.rs` as in `plan.md`, The icon and its menu: a thread with a top-level window that is never shown, the icon in the behaviour of version 4, the connected tooltip of `contracts/external-interfaces.md`, a new try every second as `Icon.added` in `data-model.md` says, adding it again when the taskbar restarts, removing it at the end, and the two log lines about a missing icon (depends on T004, T005)
- [X] T007 Write hiding and showing the real window in `src/tray.rs` as in `research.md` 4, outside an update of GPUI. Add a test that is left out of `cargo test` (`#[ignore]`): it opens a small window and hides and shows it 20 times, from normal, maximised and minimised, and once from a start without showing it; each time it must be visible, in front, and have its size and place (depends on T005)
- [X] T008 ASK FIRST: run the test of T007 (risk 1). If it fails, use the way out in `plan.md` and correct `research.md` 4 before going on (depends on T007)

**Checkpoint**: Hiding and showing works on the real Windows. The application behaves as before.

---

## Phase 3: User Story 1 - Bring the Window Back From the Tray (Priority: P1) 🎯 MVP, with User Story 2

**Goal**: One icon beside the clock; a click brings the window to the front.

**Independent Test**: Start the application, put another window over it, click the icon, then minimise it and click again.

- [X] T009 [US1] Write tests in `src/app.rs` in a headless window with the stand-in: "open" shows the window when it is behind others, minimised or hidden; the page and its state stay; "open" twice, as a double-click gives it, changes nothing more; nothing is written to the fake of Voicemeeter
- [X] T010 [US1] In `src/app.rs`, wait for the events of the tray without polling, as `quit_when_replaced` in `src/main.rs` does, and carry out "open", with its log line (depends on T009)
- [X] T011 [US1] In `src/tray.rs`, send "open" on a click and on Enter or Space, and open Windows' menu beside the icon on a right-click and from the keyboard, with "Open" as its default entry in bold. It closes on Escape and on a click elsewhere (depends on T006)
- [X] T012 [US1] In `src/main.rs`, start the icon after the earlier application has gone, and only if the settings file could be read; give it to `Shell`; remove it when the application ends, before `buffers::wait_until_done`. If the thread cannot start, log it and go on without an icon (depends on T006, T010)
- [ ] T013 [US1] ASK FIRST: run steps 1, 2 (not yet hidden), 8 and 15 of `specs/004-system-tray/quickstart.md`, and try a click while a full-screen window is in front (risk 4 of `plan.md`)

**Checkpoint**: The icon is there and opens the window. × still ends the application. The menu has only "Open"; T020 and T030 add the rest.

---

## Phase 4: User Story 2 - Close the Window, Keep It Running (Priority: P1)

**Goal**: × hides the window and the work goes on. "Exit" ends the application.

**Independent Test**: Close the window, rename a strip in Voicemeeter, and confirm that the Windows device gets the name.
Then choose "Exit" and confirm that the icon and the application are gone.

### Tests for User Story 2

- [X] T014 [P] [US2] Extend `src/settings.rs`, test first, with `Settings.tray_notice_shown` as defined in `data-model.md`; a file from before still loads
- [X] T015 [US2] Write tests in `src/app.rs` for ×: with an icon the window is hidden and the small windows close; without one the application ends; the notification comes the first time only and is remembered; unsaved changes on the Sound Fx page stay, without a question, and what is heard stays; hiding and opening 20 times writes nothing to the fakes
- [X] T016 [US2] Write tests in `src/app.rs` for the time while hidden: a renamed strip still gives its Windows device the name, a wrong format is still set again, no levels are read, a question to the user waits, and the window shows the current state when opened. Hidden for 30 seconds without an icon, the window opens; minimised that long, nothing happens
- [X] T017 [US2] Write tests in `src/app.rs` and `src/fx_page.rs` for "Exit": without unsaved changes it ends without showing the window, after an effect change that has begun; with unsaved changes the window opens and asks; "Save" and "Discard" end it, "Cancel" keeps it running with its icon; "Exit" twice asks once. Change the tests of spec 003 that expect the question from ×

### Implementation for User Story 2

- [X] T018 [US2] Write × in `src/app.rs` as in `plan.md`, Hiding and opening, with the notification, the rule of 30 seconds and the log line (depends on T010, T014 to T016)
- [X] T019 [US2] Write "Exit" in `src/app.rs` and `src/fx_page.rs` as in `plan.md`, Unsaved changes and Exit: `FxPage::may_close` serves "Exit" and no longer ×, except when there is no icon; with the log line (depends on T017, T018)
- [X] T020 [US2] In `src/tray.rs`, add "Exit" below a line to the menu, and show a notification with the texts of `contracts/external-interfaces.md` (depends on T011)
- [ ] T021 [US2] ASK FIRST: run steps 2 to 6, 12 to 14 and 16 of `specs/004-system-tray/quickstart.md`. Step 6 answers risk 2; if hidden uses more, skip the redraw requests in `src/app.rs` while hidden (depends on T012, T019, T020)

**Checkpoint**: The first useful version. The application can run without its window and can be ended.

---

## Phase 5: User Story 3 - See Whether Voicemeeter Is Connected (Priority: P2)

**Goal**: The icon and its tooltip show a lost connection.

**Independent Test**: Hide the window, close Voicemeeter, look at the icon, start Voicemeeter again.

- [X] T022 [US3] Write tests in `src/app.rs`: `Icon.look` and `Icon.tooltip` as defined in `data-model.md` for each state of the connection, also while hidden and right after the start; the tray is told only when something changes
- [X] T023 [US3] Tell the tray about the connection in `src/app.rs`, with `Icon.look` and `Icon.tooltip` as defined in `data-model.md` (depends on T022)
- [X] T024 [US3] Change the look and the tooltip of the real icon in `src/tray.rs`; an icon that is added later or again gets current `Icon.look` and `Icon.tooltip` of `data-model.md` (depends on T006)
- [X] T025 [US3] ASK FIRST: run step 7 of `specs/004-system-tray/quickstart.md`, which closes and starts Voicemeeter (depends on T023, T024)

**Checkpoint**: A hidden application no longer looks as if it were working when Voicemeeter is gone.

---

## Phase 6: User Story 4 - Start With Windows (Priority: P3)

**Goal**: A tick in the menu that starts the application hidden after signing in.

**Independent Test**: Tick it, sign out and in, and confirm that the icon is there and no window opened. Untick it and repeat.

### Tests for User Story 4

- [X] T026 [P] [US4] Write tests in a new `src/startup.rs`, named in `src/main.rs`, on registry keys made for the test and deleted after it, never on the real ones: each row of "Start with Windows" in `data-model.md`; ticking and unticking write and delete what is said there; a path with spaces; values of other programs stay
- [X] T027 [US4] Write tests in `src/app.rs` and `src/main.rs`: `--hidden` is recognised; started that way the window is not shown and reads no levels, "open" shows it, and it connects when Voicemeeter comes later; the warning about other VAIO buffers comes with the first "open", once; a problem with the settings file is shown even then

### Implementation for User Story 4

- [X] T028 [P] [US4] Write reading and switching in `src/startup.rs`, with the tick as in "Start with Windows" of `data-model.md`, `research.md` 5 and the registry table of `contracts/external-interfaces.md`, with the log line (depends on T026)
- [X] T029 [US4] Write `--hidden` in `src/main.rs` and `src/app.rs` as in `plan.md`, Hiding and opening, with the log line `started hidden` (depends on T018, T027)
- [X] T030 [US4] In `src/tray.rs`, add "Start with Windows" to the menu, between "Open" and "Exit", with the tick read each time the menu opens. If Windows refuses a change, show the notification of `contracts/external-interfaces.md` (depends on T020, T028)
- [ ] T031 [US4] ASK FIRST: run steps 9 to 11 of `specs/004-system-tray/quickstart.md`. Repeat step 15, now with the whole menu. The user signs out for step 9. At the end the tick is as the user wants it (depends on T029, T030)

**Checkpoint**: All four stories work.

---

## Phase 7: Polish

- [X] T032 [P] Bring the earlier documents into line: in `specs/001-mixer-page/spec.md` what × does, in `specs/003-sound-fx-page/spec.md` and `plan.md` that "Exit" asks about unsaved changes and × does not, and `tray_notice_shown` in `specs/001-mixer-page/contracts/settings-and-log.md`
- [X] T033 [P] In `docs/todo.md`, mark item 1 as done, bring "Now" up to date, and keep what the settings window gets from this feature
- [X] T034 Run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test`, and build the release version
- [X] T035 Write the outcome of every step into Results in `specs/004-system-tray/quickstart.md`, also of steps that were not run
- [X] T036 Refresh the knowledge graph in `graphify-out/`

---

## Dependencies & Execution Order

```text
T001 → Phase 1 → Phase 2 → US1 → US2 ──→ US4 ──┐
                             └──→ US3 ─────────┴→ Polish
```

- **US1** needs all of Phase 2. T008 decides how the window is hidden, so nothing is built on it before.
- **US2** needs the way back from US1.
- **US3** needs US1 only, for its check with a hidden window also US2.
- **US4** needs hiding and the menu of US2. `src/startup.rs` needs only T002.
- `src/app.rs` and `src/tray.rs` are used by every story, so the stories are done one after another.

### What Can Run at the Same Time

- T003 beside T001 and T002
- T009 and T010 (`src/app.rs`) beside T006 and T011 (`src/tray.rs`), after T005
- T014 beside T015 to T017
- T026 and T028 (`src/startup.rs`) beside US2 and US3
- T032 and T033 beside each other

```text
Example, after T008:
  T009, T010 src/app.rs    T011 src/tray.rs    T026, T028 src/startup.rs
```

---

## Implementation Strategy

1. **First version (MVP)**: Phases 1 to 4. US1 alone only adds a way to the front; with US2 the window can be closed.
2. **Next**: US3, then US4, then Polish.

The checks marked ASK FIRST (T008, T013, T021, T025, T031) can be put together into fewer sittings if the user prefers. T008 is
the exception: it comes before what is built on it.

Stop at each checkpoint and let the user try it. After each `/speckit-implement` run, refresh the knowledge
graph; the project's hook asks for this. Commit only when the user asks.

## Requirement Coverage

| Requirement | Tasks |
|---|---|
| FR-001 | T004, T006, T012, T013 |
| FR-002 | T003, T022 to T025 |
| FR-003 | T006, T022 to T024 |
| FR-004 | T007 to T011, T013 |
| FR-005 | T007, T015, T018, T021 |
| FR-006 | T016, T018, T021 |
| FR-007 | T014, T015, T018, T020 |
| FR-008 | T011, T020, T030 |
| FR-009 | T017, T019, T021 |
| FR-010 | T009, T015, T021 |
| FR-011 | T015, T016, T018 |
| FR-012 | T026 to T031 |
| FR-013 | T026, T028, T030, T031 |
| FR-014 | T011, T013, T031 |
| FR-015 | T013 |
| SC-001 | T013, T021 |
| SC-002 | T007, T008, T015, T021 |
| SC-003 | T021 |
| SC-004 | T022, T025 |
| SC-005 | T017, T021 |
| Knowledge graph (constitution) | T036 |
