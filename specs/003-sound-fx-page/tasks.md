---

description: "Task list for the Sound Fx page"
---

# Tasks: Sound Fx Page

**Input**: Design documents from `specs/003-sound-fx-page/`

**Prerequisites**: [plan.md](./plan.md), [spec.md](./spec.md), [research.md](./research.md),
[data-model.md](./data-model.md), [contracts/](./contracts/), [quickstart.md](./quickstart.md)

**Tests**: Included, because constitution Principle V requires them. Each test task comes before the code
it checks and must fail first. Tests sit in the file they test and use the existing fakes.

**Organization**: One phase for each user story, by priority. One exception: User Story 3 (P3) comes before User Story 5
(P2), because User Story 5 also covers editing and deleting an item that is on.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Can be done at the same time as other [P] tasks next to it (different files, nothing missing)
- **[Story]**: The user story it belongs to
- **ASK FIRST**: Changes something real on the user's computer. Get the user's OK right before running it

---

## Phase 1: Setup

- [X] T001 On branch `003-sound-fx-page`, confirm that `cargo test` and `cargo clippy --all-targets -- -D warnings` pass before anything is changed, so that later failures belong to this feature. No new dependency goes into `Cargo.toml`

---

## Phase 2: Foundational

**Purpose**: What every story needs

- [X] T002 Write tests in a new `src/fx.rs`, named in `src/main.rs`: for each of the 12 types in "Types and their values" of `data-model.md`, the ranges, the neutral values and every strip and bus where it can be used, also for a limiter below -20 dB; amount or details, never both; the parameters of an item on a strip and on a bus, against the table in `contracts/external-interfaces.md`
- [X] T003 Write the types in `src/fx.rs`, without window code: `Item.effect` with the values, `Band.shape`, `Band.frequency`, `Band.level` and `Band.q`, all as defined in `data-model.md`; where an item can be used; the one list of parameters with values that `plan.md` describes under Values and changes (depends on T002)
- [X] T004 Extend `src/settings.rs`, tests first, with the entries `effects` and `uses` of `contracts/external-interfaces.md`: `Item.name`, `Item.effect`, `Use.effect` and `Use.before` as defined in `data-model.md`. Tests: files from before still load, everything is the same after saving and loading, equal channels of an equalizer are left out of `Use.before`, and each kind of wrong entry in the contract is named (depends on T003)
- [X] T005 [P] In `src/app.rs`, make Sound Fx a page of the sidebar, with an empty `src/fx_page.rs` named in `src/main.rs`. Only the page that is shown is drawn. Tests: open it by mouse and keyboard, the current page is marked, Audio Map stays unavailable, and the page also opens without Voicemeeter

**Checkpoint**: The other pages work exactly as before, and an empty Sound Fx page can be opened.

---

## Phase 3: User Story 1 - Create a named effect (Priority: P1) 🎯 MVP

**Goal**: Make items of every kind and keep them.

**Independent Test**: Create one item of each kind, restart the application, and confirm that all are still there with the
same names and values. Voicemeeter is not needed.

### Tests for User Story 1

- [X] T006 [P] [US1] Write tests in `src/fx.rs` for the curve of a 6-band equalizer: each value of the table in `research.md` 2 within 0.3 dB, for the middle of the notch only that it is below -60 dB, several bands together, and a flat line for a new item.
- [X] T007 [US1] Write page tests in `src/fx_page.rs` in a headless window: 7 buttons in the order of FR-002 with the chosen one marked; the "Add" button named after the kind; the type is asked for Effect and Equalizer only; create, save and find one item of each type, by mouse and by keyboard only; an empty name, a name in use in other capitals, and spaces at the ends; cancel adds nothing; nothing is written to the fake of Voicemeeter

### Implementation for User Story 1

- [X] T008 [P] [US1] Write the calculation of the curve in `src/fx.rs` with the Q of `research.md` 2 (depends on T006)
- [X] T009 [US1] Write the page in `src/fx_page.rs`: kind buttons that continue on a second row, "Add" with the choice of type, and the scrolling list with names as headers. What is above the list stays (depends on T005, T007)
- [X] T010 [US1] Write the editor in `src/fx_page.rs` inside the list, as in `plan.md`, The page: `Editor.Name, values` as defined in `data-model.md`, a field for `Item.name` (`data-model.md`) that says where a taken name is used, and one slider with its number for each value of the type. If the settings file cannot be saved, the editor stays open with the error (depends on T004, T009)
- [X] T011 [US1] Add the 6-band equalizer to the editor in `src/fx_page.rs`: the curve with 6 numbered points that can be dragged, and for each band `Band.shape`, `Band.frequency`, `Band.level` and `Band.q` as defined in `data-model.md`, each shown only for the shapes that use it. Tests: dragging a point changes the numbers, changing a number moves the point, and both stop at the ends of the ranges (depends on T008, T010)
- [X] T012 [US1] Ask "Save", "Discard" or "Cancel" when there is something in `Editor.Unsaved` (`data-model.md`): in `src/fx_page.rs` when another kind or item is chosen, in `src/app.rs` when another page is opened or the window is closed, before `quit_with` in `src/main.rs` ends the application. Tests for each of the three answers in each case, and no question without changes (depends on T010)
- [ ] T013 [US1] Run steps 1 and 2 of `specs/003-sound-fx-page/quickstart.md` with the built application

**Checkpoint**: Items can be made and kept. Nothing can change any sound yet.

---

## Phase 4: User Story 2 - Understand what a kind does (Priority: P2)

**Goal**: Plain words for every kind and setting.

**Independent Test**: Ask someone without audio knowledge to choose the kind that silences a microphone between sentences.

- [X] T014 [US2] Write page tests in `src/fx_page.rs`: a sentence for each kind; an explanation for each value of each type; where an item can be used, also for a limiter below -20 dB and one above 0 dB; the notes for Reverb and Delay of FR-014; one amount slider first, with the details one click away
- [X] T015 [US2] Write these texts in `src/fx.rs`, taking over those of the placeholder in `src/effects.rs`, and show them in `src/fx_page.rs` (depends on T014)
- [X] T016 [US2] Add the switch between "Amount" and "Details" for Compressor and Noise Gate to `src/fx_page.rs`. Changing to the details starts with the ones that follow from the amount (`research.md` 3), so the sound stays the same. Changing back says that the details are lost (depends on T015)
- [ ] T017 [US2] Run step 3 of `specs/003-sound-fx-page/quickstart.md`. Only the user can find people without audio knowledge for it

**Checkpoint**: The page explains itself.

---

## Phase 5: User Story 4 - Get here from a strip or bus (Priority: P2)

**Goal**: The Fx button leads to the user's items and to the page.

**Independent Test**: Press "Fx" on A1, press "Add effects", and confirm that the main window shows the Sound Fx page.

- [X] T018 [US4] Replace the test `the_button_opens_one_window_with_what_fits` in `src/effects.rs`: the items that fit are listed by kind, on a hardware strip, on Virtual In 2, on another virtual strip and on a bus; kinds without an item keep their explanation; an item saved or renamed meanwhile appears in the open window; "Add effects" shows the page, also when the main window is minimized or behind others, and by keyboard
- [X] T019 [US4] In `src/effects.rs`, list the user's items as in `plan.md`, The effects window. Enable the button marked `TODO(SOUND_FX_PAGE)`, let it open the page through `src/mixer_page.rs` and `src/app.rs`, and remove the marker and the note that the page is not ready. This is the first half of the Required Task of the spec, FR-018 and FR-019; the switches follow in T030 (depends on T018)
- [ ] T020 [US4] Run step 5 of `specs/003-sound-fx-page/quickstart.md`

**Checkpoint**: The placeholder is gone.

---

## Phase 6: User Story 3 - Find, change and delete effects (Priority: P3)

**Goal**: Work with items that exist.

**Independent Test**: With three items in one kind, edit one, rename one and delete one, and confirm that nothing else
changed.

- [X] T021 [US3] Write page tests in `src/fx_page.rs`: only the items of the chosen kind; edit and save, edit and cancel; rename to a free and to a taken name, and only in other capitals; delete with "yes" and "no"; a kind without items points to the "Add" button; an item made by hand in the settings file; all of it by keyboard, with the focus in a sensible place after deleting
- [X] T022 [US3] Add "Edit", "Rename" and "Delete" to each item in `src/fx_page.rs`, with a question before deleting. Renaming changes `Item.name` and `Use.effect` (`data-model.md`) in one save (depends on T021)
- [ ] T023 [US3] Run step 4 of `specs/003-sound-fx-page/quickstart.md`

**Checkpoint**: The page is complete for items that are not on.

---

## Phase 7: User Story 5 - Switch an effect on and off (Priority: P2)

**Goal**: Hear an item where it is switched on, and get the old sound back.

**Independent Test**: Switch "Clear voice" on for Hardware In 1 and compare its equalizer in Voicemeeter with the item. Switch
it off and compare again. Nothing else in Voicemeeter changed.

### Tests for User Story 5

- [X] T024 [US5] Give the fake in `src/remote.rs` the parameters of `contracts/external-interfaces.md`, with the neutral values, and what the real one does (`research.md` 1, 3 and 7): it limits values, an amount sets its details, and the noise remover switches the voice changer off
- [X] T025 [P] [US5] Write tests in `src/fx.rs`: every row of "Change of an effect" in `data-model.md` and its pace, up and down, among them a boost that jumps to another frequency, an amount that is already there with other details, and going back to an amount with other details; every row of "States", with values that differ by less and by more than 0.01, and with details that no longer fit their amount
- [X] T026 [US5] Write tests in `src/mixer.rs` with the fake for changes in stages: a level that rises by more than 6 dB takes 0.3 seconds, with at most 6 dB in each step; a newer change continues from where the last one is; every value is limited to its own range before it is written, also `Comp.GainIn`, `Comp.GainOut` and `EQGain1`, whose names look like volume sliders; no volume slider or mute is written; a refused and an ignored value give one error; losing Voicemeeter in the middle writes nothing more; every value written is logged (depends on T024)

### Implementation for User Story 5

- [X] T027 [US5] Write the stages, the pace and the comparison in `src/fx.rs`, as in "Change of an effect" and "States" of `data-model.md` (depends on T025)
- [X] T028 [US5] In `src/mixer.rs`, carry out changes in stages on top of what already writes, confirms and repeats, and read the parameters of the places in use again whenever Voicemeeter reports a change. The rules that go by "Gain" in a name stay for volume sliders only. After each write of the noise remover, write `Pitch.On` if the voice changer was on or is about to be (depends on T026, T027)
- [X] T029 [US5] Write switching on, switching to another item, setting again and switching off, following the table of actions in `data-model.md`, with tests first: `Use.effect` and `Use.before` (`data-model.md`) are saved before the first write, nothing is written if that fails, and they are removed only after Voicemeeter has confirmed the old values. Test every row; for every type at every place where it fits, that on and off leaves all values as they were and touches only those of its type; a restart in between, also in the middle of switching off; and that nothing is written at the start or after Voicemeeter comes back. The rules go into `src/fx.rs`, reading and writing stay in `src/mixer.rs` (depends on T004, T028)
- [X] T030 [US5] Put a switch beside each item in `src/effects.rs`, and "Changed in Voicemeeter", "Set again" and "Switch off" where it applies. Unavailable with the reason while Voicemeeter is not connected. This is the second half of the Required Task of the spec, FR-019. Window tests: by mouse and keyboard, replacing one of the same kind, two kinds together, a change from outside, and an error that names the item and the place (depends on T019, T029)
- [X] T031 [US5] In `src/fx_page.rs`, show where each item is on (FR-014a) and send changes there while the user makes them, following the rows Change, Cancel, Save and Delete of the table of actions in `data-model.md`. Names the places before deleting, and before saving where the item no longer fits. "Discard" while closing the window waits as in `plan.md`, Unsaved changes. Says that nothing is heard for a new item or one that is on nowhere. Page tests: on in two places, one of them changed in Voicemeeter; cancel, save, delete; a limiter that no longer fits a bus; editing and deleting without Voicemeeter (depends on T022, T029)
- [X] T032 [US5] Mark the Fx button in `src/mixer_page.rs` while an item is on there, not by colour alone, and name the items in its tooltip and for screen readers (FR-028), as in `plan.md`, The Fx button. Tests on the Mixer and the Audio Flow page (depends on T029)
- [X] T033 [US5] **ASK FIRST** Add and run an ignored test in `src/fx.rs` on Hardware In 5 and B3: stop unless both are silent, without a device and without sends; save Voicemeeter's settings with `Command.Save`; switch each type on and off and compare all values of the strip and the bus; check that writing an amount whose details are already there changes none of them, and that it puts all others of a compressor back to neutral (open in `research.md` 3); restore everything even if it fails. Record the result in `specs/003-sound-fx-page/research.md` (depends on T029)
- [ ] T034 [US5] **ASK FIRST** Run steps 6 to 10 and 13 to 16 of `specs/003-sound-fx-page/quickstart.md` with the user, who judges by ear whether changes are smooth and whether the voice changer has a gap (depends on T030 to T033)

**Checkpoint**: Items can be heard, changed while listening, and switched off without a trace.

---

## Phase 8: User Story 6 - Choose where reverb and delay are heard (Priority: P3)

**Goal**: A reverb is heard without knowing Voicemeeter's second setting.

**Independent Test**: In Voicemeeter, turn the reverb return of all buses down. Switch on a Reverb item for a strip and follow
only what the application says until it is heard on one bus and not on another.

- [X] T035 [US6] Write tests in `src/mixer.rs` for "Bus that plays reverb or delay" in `data-model.md`: on, off, a bus that takes back less already, gradual changes, and that the shared reverb stays on while another strip uses it, whichever is switched off first. Window tests in `src/effects.rs`: 8 switches only while such an item is on, the warning while none is chosen, no bus chosen automatically, the same choice in the windows of two strips, and the buses get back what they had after the last one is switched off
- [X] T036 [US6] Write the switches in `src/mixer.rs` and show them in `src/effects.rs` below a Reverb or Delay that is on, with the note that they count for all strips and, for Delay, the one about echoes and C5 (depends on T030, T035)
- [X] T044 [US6] Show sliders for the reverb and delay a bus plays in its effects window in `src/effects.rs`, with tests, and bring back what the buses had in `src/fx.rs` when the last such item is switched off (depends on T036)
- [ ] T037 [US6] **ASK FIRST** Run steps 11 and 12 of `specs/003-sound-fx-page/quickstart.md` with the user (depends on T036)

**Checkpoint**: All 12 types can be used from the application alone, apart from the echoes of the delay.

---

## Phase 9: Polish

- [X] T038 [P] Update `specs/001-mixer-page/spec.md` FR-008g and `docs/terminology.md`, where they still call the effects window or the Sound Fx page a placeholder
- [X] T039 Go through the page and the window with the keyboard only. Check that no state is shown by colour alone and that every control has a name for screen readers; fix what is missing in `src/fx_page.rs` and `src/effects.rs`
- [X] T040 With 100 items and an equalizer on at all 8 buses in the fakes, check in the preview in `src/app.rs` that a list appears within 0.2 seconds, that dragging a band stays smooth while every value is logged, and that the log has no warning about slow steps. Look at pictures of the page in a wide and a narrow window and with 125% scaling
- [X] T041 Run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and all tests; check that no private name, path or device is in the changed files
- [ ] T042 **ASK FIRST** Run what is left of `specs/003-sound-fx-page/quickstart.md` with the user and record the results there
- [X] T043 Refresh the knowledge graph in `graphify-out/graph.json` with `/graphify . --update`, as the constitution asks after each change of code or documents

---

## Dependencies & Execution Order

```text
T001 → Phase 2 → US1 → US2
                  ├──→ US4 ──┐
                  └──→ US3 ──┴→ US5 → US6 → Polish
```

- **US1** needs all of Phase 2.
- **US2, US3 and US4** need items, so they need US1. They do not need each other.
- **US5** needs the list in the window from US4, and editing and deleting from US3. T024 to T028 need only Phase 2.
- **US6** needs the switches of US5.
- US1, US2 and US3 share `src/fx_page.rs`, so they are done one after another.

### What Can Run at the Same Time

- T005 beside T002 to T004
- T006 and T008 beside T007 and T009
- T024 to T028 beside US2, US3 and US4, apart from the texts of T015 in `src/fx.rs`
- US4 beside US2 or US3

```text
Example, after T001:
  T002 to T004 src/fx.rs, src/settings.rs    T005 src/app.rs, src/fx_page.rs
  (both add one line to src/main.rs)
```

---

## Implementation Strategy

1. **First version (MVP)**: Phases 1 to 3. The page only stores items, so it cannot change any sound.
2. **Useful version**: add US2, US4, US3 and US5. This is the first one in which items can be heard.
3. **Complete version**: add US6, then Polish.

Stop at each checkpoint and let the user try it. After each `/speckit-implement` run, refresh the knowledge
graph; the project's hook asks for this. Commit only when the user asks.

## Requirement Coverage

| Requirement | Tasks |
|---|---|
| FR-001 | T005 |
| FR-002, FR-003 | T007, T009 |
| FR-004, FR-014 | T014, T015, T036 |
| FR-005 | T007, T010, T021, T022 |
| FR-006 | T004, T007, T010, T021 |
| FR-007 to FR-009 | T002, T003, T007 |
| FR-010 | T014, T016 |
| FR-011 | T006, T008, T011 |
| FR-012 | T007, T010, T012, T021, T031 |
| FR-012a, FR-014a | T031 |
| FR-013 | T002, T003, T014 |
| FR-015 | T004 |
| FR-016 | T007, T021, T030, T039 |
| FR-017 | T007, T021 |
| FR-018 | T018, T019 |
| FR-019 | T018, T019, T030 |
| FR-020, FR-020a, FR-021 to FR-023 | T025 to T030 |
| FR-024, FR-025 | T022, T031 |
| FR-026 | T025 to T028 |
| FR-027 to FR-027b | T025, T035, T036, T044 |
| FR-028 | T032 |
| FR-029 | T026, T028 |
| SC-001, SC-003, SC-004 | T007, T013 |
| SC-002 | T017 |
| SC-005, SC-009, SC-012 | T002, T029, T033, T034 |
| SC-006 | T007, T021 |
| SC-007 | T040 |
| SC-008, SC-011, SC-013 | T030, T031, T034 |
| SC-010 | T026, T034 |
| Knowledge graph (constitution) | T043 |
