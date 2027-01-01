---

description: "Task list for the Hotkeys page"
---

# Tasks: Hotkeys Page

**Input**: Design documents from `specs/006-hotkeys-page/`

**Prerequisites**: [plan.md](./plan.md), [spec.md](./spec.md), [research.md](./research.md),
[data-model.md](./data-model.md), [contracts/](./contracts/), [quickstart.md](./quickstart.md)

**Tests**: Included, because constitution Principles I and V require them. Each test task comes before the code it checks and must fail
first. Tests sit in the file they test and use the existing fakes.

**Organization**: One phase for each user story, by priority.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Can be done at the same time as other [P] tasks next to it (different files, nothing missing)
- **[Story]**: The user story it belongs to
- **ASK FIRST**: Presses keys, changes a real mute, opens windows or changes Windows. Get the user's OK right before running it

---

## Phase 1: Setup

- [X] T001 On branch `006-hotkeys-page`, confirm that `cargo test` and `cargo clippy --all-targets -- -D warnings` pass before anything is changed. Add the features of the `windows` crate for raw input and the keyboard to `Cargo.toml` (`plan.md`, Technical Context); no new crate
- [X] T002 Measure what raw input of a mouse costs, with an ignored test in a new `src/keys.rs`, named in `src/main.rs`: processor time of the thread for each event, with the thread's cycle counter, while the mouse is moved (ASK FIRST: the user moves it, or a script does). Write the result and the decision, raw input or asking every 15 ms, into `specs/006-hotkeys-page/research.md` 1 and `plan.md`, Risks (depends on T001)

---

## Phase 2: Foundational

**Purpose**: Hotkeys in the settings file, and keys from Windows. Every story needs both

- [X] T003 Write tests in `src/keys.rs`: every name in "Names of keys" of `contracts/external-interfaces.md` is read and written back, in capital and small letters; `Key 186`; the keys that `data-model.md`, Key, excludes are refused; raw input of a key and of the middle and side buttons becomes the right key and "down" or "up", and everything else becomes nothing (depends on T002)
- [X] T004 Write the key with its names and the reading of raw input in `src/keys.rs` (depends on T003)
- [X] T005 Write tests in a new `src/hotkeys.rs`, named in `src/main.rs`, and in `src/settings.rs`: the example of `contracts/external-interfaces.md` is read and written back; a file without hotkeys loads and is written without them; each broken rule for `Hotkey.action`, `Hotkey.keys` and `Hotkey.apply_to` in `data-model.md` is refused with the number of the entry; when a hotkey is complete (depends on T004)
- [X] T006 Write `Hotkey` with its action and targets in `src/hotkeys.rs`, with `Hotkey.action`, `Hotkey.keys` and `Hotkey.apply_to` as defined in `data-model.md`, and `Settings.hotkeys` with its checks, as defined there too, in `src/settings.rs` (depends on T005)
- [X] T007 Write tests in `src/keys.rs` for the part of the thread that does not need Windows: only chosen keys are reported, each press and release once however often Windows repeats it; a key that is down when it becomes chosen counts only after its release; a key that Windows calls "up" while it is held is reported as released, marked as a guess; without chosen keys nothing is asked for, and the mouse only for a mouse button (depends on T004)
- [X] T008 Write the thread in `src/keys.rs` as in `plan.md`, From a key to a mute: window that is never shown, raw input for the chosen keys, the look every 100 ms only while one is held, and a channel to the application. Put it behind a trait with a stand-in for tests, as `Tray` in `src/tray.rs` (depends on T007)

**Checkpoint**: The application behaves as before. Keys can be received, and hotkeys can be kept.

---

## Phase 3: User Story 1 - Mute With a Key (Priority: P1) 🎯 MVP

**Goal**: The user adds "Toggle mute" on the new page, and the key works everywhere.

**Independent Test**: Add the hotkey, bring another program to the front, press the key twice, and see the strip muted and unmuted in
Voicemeeter.

- [X] T009 [P] [US1] Write tests in `src/hotkeys.rs` for `State.held`, `State.active` and "Begin" in `data-model.md`: other keys held as well; Ctrl+M beside M; releasing Ctrl begins nothing; two hotkeys with the same keys both begin; "Toggle mute" with none, some and all targets muted, also a bus, a cell and an empty cell; an incomplete hotkey does nothing (depends on T006)
- [X] T010 [US1] Write the rules for beginning and for "Toggle mute" in `src/hotkeys.rs`, with `State.held` and `State.active` as defined in `data-model.md`. They return commands and know neither Windows nor `Mixer` (depends on T009)
- [X] T011 [P] [US1] Write tests in `src/keys.rs` for every row of "Choosing keys (`Recorder`)" in `data-model.md` (depends on T008)
- [X] T012 [US1] Write the `Recorder` in `src/keys.rs` as defined in `data-model.md`, Choosing keys, and let the thread use it for all keys only while the user chooses (depends on T011)
- [X] T013 [US1] Write tests in `src/app.rs` with the stand-in for the keys and the fake Voicemeeter: a press mutes the strip, bus or cell with the same write and log line as a click, also while the window is hidden; without a connection nothing is written, also not later; a changed list of hotkeys changes what is watched; a file without hotkeys watches nothing (depends on T010, T012)
- [X] T014 [US1] In `src/app.rs`, connect the thread, the rules and `Mixer` as in `plan.md`, From a key to a mute and The rules; start the thread in `src/main.rs` (depends on T013)
- [X] T015 [US1] Write tests in a new `src/hotkeys_page.rs`, named in `src/main.rs`: the empty page; "Add hotkey"; choosing keys by the stand-in; Space and Enter press nothing meanwhile; choosing ends as in `data-model.md`, Choosing keys, also with another page or window; no hotkey acts meanwhile; the grid has all 80 targets with the user's names, their positions, and the order of the Mixer page; a refused saving shows the reason and leaves the hotkey; all of it with the keyboard and with names for a screen reader (depends on T014)
- [X] T016 [US1] Write the page in `src/hotkeys_page.rs` as in `plan.md`, The page, with the texts of `contracts/external-interfaces.md` and with "Toggle mute" as the only action so far; put "Hotkeys" below "Sound Fx" in the side bar in `src/app.rs`, with the question about unsaved effects as for the other pages (depends on T015)

**Checkpoint**: "Toggle mute" works for strips, buses and cells. This can be used already.

---

## Phase 4: User Story 2 - Talk or Be Silent While a Key Is Held (Priority: P1)

**Goal**: "Push to talk" and "Push to mute", which never leave a microphone open by mistake.

**Independent Test**: Add "Push to talk" for a strip, hold the key, see the strip unmuted, release it, and see it muted.

- [X] T017 [US2] Write tests in `src/hotkeys.rs` for `State.silenced`, every row of "What a press and a release do" with the rules 1 to 3, and every row of "When hotkeys are let go" in `data-model.md`, where nothing may be unmuted; "Connected" mutes all targets of "Push to talk", and a later unmute by hand stays until the next press and release; 1000 random presses, releases, clicks and changes of the list, with guessed releases among them, after which no target of a "Push to talk" was left open by a hotkey, and no guess has opened anything (depends on T016)
- [X] T018 [US2] Write both actions in `src/hotkeys.rs`, with `State.silenced` as defined in `data-model.md` (depends on T017)
- [X] T019 [US2] Write tests in `src/app.rs`: targets are muted at the start, when Voicemeeter comes back and when the hotkey becomes complete; a held "Push to talk" is muted, with a write that reaches the fake, when the window is closed with ×, with "Exit", by a second start, and when the hotkey is changed or deleted (depends on T018)
- [X] T020 [US2] In `src/app.rs`, mute when connected and before the end, as in `plan.md`, Before the end. Offer both actions in `src/hotkeys_page.rs`, with the text for "Push to talk" (depends on T019)

**Checkpoint**: The two actions work, also when the application ends.

---

## Phase 5: User Story 4 - Look After the List (Priority: P1)

**Goal**: Every hotkey can be changed and deleted, and its line says what is wrong with it.

**Independent Test**: Add two hotkeys, change the keys of the first, delete the second, restart the application, and see one hotkey that
works with the new keys.

- [X] T021 [US4] Write tests in `src/hotkeys_page.rs`: a changed action, key or target works at once and is in the file; "Delete" removes only that line, and its keys are no longer watched; every row of "What a line says" in `data-model.md`; a changed name of a strip is shown; 30 hotkeys can be scrolled (depends on T020)
- [X] T022 [US4] Write what is missing for that in `src/hotkeys_page.rs`: "Delete", the notes with the texts of `contracts/external-interfaces.md`, and the log line for the number of hotkeys (depends on T021)

**Checkpoint**: All mute hotkeys are complete.

---

## Phase 6: User Story 3 - Open a Page With a Key (Priority: P2)

**Goal**: A key brings the window to the front with the Mixer page or the Audio Flow page.

**Independent Test**: Add "Open Mixer page", show the Sound Fx page, hide the window, press the key, and see the Mixer page in front.

- [X] T023 [US3] Write tests in `src/app.rs` and `src/hotkeys.rs`: both actions from another page, minimised, hidden and without a tray icon; with the page already in front nothing changes; with an unsaved effect the window comes to the front and asks; choosing one of these actions empties `Hotkey.apply_to`, and it needs none (depends on T022)
- [X] T024 [US3] Write both actions in `src/hotkeys.rs` and `src/app.rs`, with `open` and `show` as the tray and the side bar use them, and offer them in `src/hotkeys_page.rs` without "applies to" (depends on T023)

**Checkpoint**: All five actions work.

---

## Phase 7: First Check With the User

- [X] T025 Run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test`, and build the release version (depends on T024)
- [X] T026 (the user tried "Toggle mute" and called it done; steps 3 to 12, 18 and 19 were not run, see Results) ASK FIRST: go through steps 1 to 12, 18 and 19 of `specs/006-hotkeys-page/quickstart.md` with the user, after a copy of the settings file. Write the outcome of every step into its Results, also of steps that were not run (depends on T025)

**Checkpoint**: The feature is complete without administrator programs, and can be given to the user.

---

## Phase 8: User Story 5 - Hotkeys Over Programs That Run as Administrator (Priority: P3)

**Goal**: With the user's permission, given once, hotkeys act there too.

**Independent Test**: Switch it on, allow it, bring a program that runs as administrator to the front, press the keys of "Toggle mute", and see
the strip muted. Sign in to Windows again and repeat it, without being asked.

- [x] T027 [US5] Add the features of the `windows` crate for the Task Scheduler to `Cargo.toml`. Write tests in a new `src/administrator.rs`, named in `src/main.rs`: the description of the task has the settings and rights of `contracts/external-interfaces.md`, In Windows, also with special characters in the path; the three arguments are recognised and nothing else is; every row of "Over programs that run as administrator" in `data-model.md` follows from what Windows and the second process say (depends on T026)
- [x] T028 [US5] Write `--allow-keys` and `--forbid-keys` in `src/administrator.rs` as in `plan.md`, Over programs that run as administrator, and handle the arguments in `src/main.rs` before anything else (depends on T027)
- [x] T029 [US5] ASK FIRST, the user answers Windows' permission window: run `--allow-keys`, start the task without administrator rights, try step 16 of `specs/006-hotkeys-page/quickstart.md`, run `--forbid-keys`, and confirm that nothing is left. If the task cannot be started, or can be changed, stop here, put User Story 5 off in `spec.md` and `docs/todo.md`, take the code of T027 and T028 out, and tell the user (depends on T028). Done on 2027-01-02: it starts without a question, cannot be changed, and nothing was left. That the process has administrator rights is still to be confirmed in T034
- [x] T030 [US5] Write tests in `src/keys.rs` for the messages of `contracts/external-interfaces.md`, Between the two processes: a wrong version is not used; the second process accepts only that message and only possible keys; while it reports, the application's own reports do not count; when it ends, the application listens itself again and held keys count as released (depends on T029)
- [x] T031 [US5] Write `--watch-keys` in `src/administrator.rs` and `src/keys.rs`: the same thread code, the message in both directions, and its end with the application. It must not read the settings or open Voicemeeter (depends on T030)
- [x] T032 [US5] Write tests in `src/hotkeys_page.rs`: the switch and its text in every state of "Over programs that run as administrator" in `data-model.md`; a refused permission leaves the switch as it was, in both directions; nothing of it is in the settings file (depends on T031)
- [x] T033 [US5] Put the switch on the page in `src/hotkeys_page.rs`, with the states of `Administrator` as defined in `data-model.md`, and start the task in `src/app.rs` when there are hotkeys that can act, both without blocking the window (depends on T032)
- [x] T034 [US5] ASK FIRST: build the release version and go through steps 8 and 13 to 17 of `specs/006-hotkeys-page/quickstart.md` with the user. Write the outcome into its Results. At the end the switch is as the user wants it (depends on T033). Done on 2027-01-02 for steps 14, 16 and 17; steps 8, 13 and the rest of 15 are open, see `docs/todo.md`

**Checkpoint**: All five stories work.

---

## Phase 9: Polish

- [x] T035 [P] Bring the earlier documents into line: the new page in the side bar in `specs/001-mixer-page/spec.md`, `hotkeys` and the log lines in `specs/001-mixer-page/contracts/settings-and-log.md` (depends on T034)
- [x] T036 [P] In `docs/todo.md`, mark item 3 as done, bring "Now" and the suggested order up to date, and note for MicTray what this feature already does for its hotkey (depends on T034)
- [x] T037 Run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` once more (depends on T001 to T036)
- [x] T038 Refresh the knowledge graph in `graphify-out/` (depends on T037)

---

## Dependencies & Execution Order

```text
Setup → Foundational → US1 → US2 → US4 → US3 → first check → US5 → Polish
```

- **US1** makes the page and the way from a key to a mute, which all others use.
- **US2**, **US4** and **US3** each add to it and could change places. They are done one after another, because they change the same files.
- **US5** comes after the first check, so that a failure there does not hold up the rest. T029 decides whether it is built.

### What Can Run at the Same Time

- T009 and T010 (`src/hotkeys.rs`) beside T011 and T012 (`src/keys.rs`)
- T007 and T008 (`src/keys.rs`) beside T006 (`src/hotkeys.rs`, `src/settings.rs`)
- T035 and T036

```text
Example, after T008:
  T009, T010 src/hotkeys.rs    T011, T012 src/keys.rs
```

---

## Implementation Strategy

1. **First version (MVP)**: Phases 1 to 3. "Toggle mute" from everywhere.
2. **Next**: US2, US4 and US3. Then the first check with the user.
3. **Last**: US5, if its first check works, then Polish.

The user is needed for T002, T026, T029 and T034. After the `/speckit-implement` run, refresh the knowledge graph; the project's hook asks for
this. Commit only when the user asks.

## Requirement Coverage

| Requirement | Tasks |
|---|---|
| FR-001 | T016 |
| FR-002 | T015, T016, T021 |
| FR-003 | T015, T016, T021, T022 |
| FR-004 | T015, T016 |
| FR-005 | T003, T004, T011, T012, T026 |
| FR-006 | T011, T012, T015, T026 |
| FR-007 | T008, T013, T026 |
| FR-008 | T008, T026 |
| FR-009 | T009, T010 |
| FR-010 | T007, T009, T026 |
| FR-011 | T007, T008, T030 |
| FR-012 | T021, T022, T033 |
| FR-013 | T009, T010, T017, T018, T023, T024 |
| FR-014 | T006, T009, T015, T016 |
| FR-015 | T017 to T020, T026 |
| FR-016 | T007, T008, T017 to T020, T026 |
| FR-017 | T013, T014, T026 |
| FR-018 | T013, T014 |
| FR-019 | T005, T006, T026 |
| FR-020 | T007, T013, T026 |
| FR-021 | T030, T031, T033, T034 |
| FR-022 | T028, T029, T032 to T034 |
| FR-023 | T030, T031, T034 |
| FR-024 | T027 to T029, T034 |
| FR-025 | T028, T029, T034 |
| SC-001 | T026 |
| SC-002 | T026 |
| SC-003 | T017, T026 |
| SC-004 | T026 |
| SC-005 | T005, T021, T026 |
| SC-006 | T002, T026 |
| SC-007 | T034 |
| Constitution I and V, tests for writes | T009, T013, T017, T019 |
| Knowledge graph (constitution) | T038 |
