---

description: "Task list for the Audio Flow page"
---

# Tasks: Audio Flow Page

**Input**: Design documents from `specs/002-audio-flow-page/`

**Prerequisites**: [plan.md](./plan.md), [spec.md](./spec.md), [research.md](./research.md),
[data-model.md](./data-model.md), [contracts/](./contracts/), [quickstart.md](./quickstart.md)

**Tests**: Included, because constitution Principle V requires them. Each test task comes before the code
it checks and must fail first. Tests sit in the file they test and use the existing fakes.

**Organization**: One phase for each user story, in the order of the spec.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Can be done at the same time as other [P] tasks next to it (different files, nothing missing)
- **[Story]**: The user story it belongs to
- **ASK FIRST**: Changes something real on the user's computer. Get the user's OK right before running it

---

## Phase 1: Setup

- [X] T001 On branch `002-audio-flow-page`, confirm that `cargo test` and `cargo clippy --all-targets -- -D warnings` pass before anything is changed, so that later failures belong to this feature. No new dependency goes into `Cargo.toml`

---

## Phase 2: Foundational

**Purpose**: What every story needs

- [X] T002 Move the parts both pages need out of `src/mixer_page.rs` into `src/controls.rs`, named in `src/main.rs` like each new file after it: the larger slider, mute button, tiles, messages and the layer with the moving bars, which then takes the sliders of the page that is shown. Name with position and format, Fx button and slider with double-click stay functions of the Mixer page, because their clicks belong to it; the Audio Flow page asks it to draw them. Only moved, nothing changed: all existing tests must pass without being edited, except for their imports
- [X] T003 [P] Extend `src/settings.rs` with tests first, as in `contracts/external-interfaces.md`: `Settings.applications.<file>.strip` becomes optional, `Settings.outputs` and `Settings.inputs` are new, all as defined in `data-model.md` under Settings. Tests: files from before still load, each kind of wrong entry in the contract is named, and nothing is written for empty lists. Adjust the callers of `Application::strip` in `src/app.rs` and `src/sources.rs`; an application without a strip is never routed
- [X] T004 In `src/app.rs`, let the sidebar switch between Mixer and Audio Flow, with an empty `src/flow_page.rs`. Both pages stay in memory. Leaving the Mixer page closes its open strips in `src/mixer_page.rs`. Only the page that is shown is drawn and listened for. Tests: switching by mouse and keyboard, the current page is marked, strips are closed on return, Audio Map and Sound Fx stay unavailable (depends on T002, T003)

**Checkpoint**: The Mixer page works exactly as before, and an empty Audio Flow page can be opened.

---

## Phase 3: User Story 1 - See where all audio goes (Priority: P1) 🎯 MVP

**Goal**: Four sections with every item and a line for every route. It cannot change anything yet.

**Independent Test**: Set up routes in Voicemeeter and Windows, open the page without touching it, and confirm that there is
a line for every route and none that does not exist.

### Tests for User Story 1

- [X] T005 [US1] Write tests in `src/flow.rs` with the fakes: every row of the tables Item and Line in `data-model.md`; the order of the Mixer page; an application on two strips, on a device without a strip, and waiting; one that only records another gets no line; the same device under two kinds; ASIO inputs only while A1 uses ASIO and the strip has no input device; two buses on one device; an unplugged device; an added ASIO input while A1 uses no ASIO; one of Voicemeeter's own outputs, only while a strip uses it; which items stand out for an item in each section; and that nothing is written

### Implementation for User Story 1

- [X] T006 [US1] Write `src/flow.rs`: the items of the four sections with `Item.Title, icon` and `Item.Note`, and the lines with `Line.From, to`, `Line.Waiting` and `Line.Stands out`, as defined in `data-model.md`. No window or Windows code (depends on T005)
- [X] T007 [US1] Write the four sections in `src/flow_page.rs`: headings with the user's general words, items with icon, title and note, and for strips and buses `Item.Position, bit depth and sample rate, Fx` from `data-model.md`, drawn with `src/controls.rs`. Each section scrolls. Without Voicemeeter, the page shows the same message as the Mixer page (depends on T004, T006)
- [X] T008 [US1] Draw the lines in a layer over `src/flow_page.rs` as in `plan.md`, Lines and dots: curves from the places the page has noted, kept until something moves, dashed while waiting, ending at the edge of a section for items out of sight (depends on T007)
- [X] T009 [US1] In `src/flow_page.rs`, make the path of the item under the mouse or with the focus stand out, and dim the rest (depends on T008)
- [X] T010 [US1] Write page tests in `src/flow_page.rs` in a headless window: items in each section, lines between the right places, a change in a fake appears within a second, scrolling, standing out, and the message without Voicemeeter. Opening the page writes nothing
- [X] T011 [US1] Run steps 1 to 3 of `specs/002-audio-flow-page/quickstart.md` with real Voicemeeter. The user makes the changes in Voicemeeter's window

**Checkpoint**: A useful picture of the whole setup that cannot change any sound.

---

## Phase 4: User Story 2 - Send applications and microphones to a strip (Priority: P2)

**Goal**: Drag an application or microphone onto a strip, or connect it from a list.

**Independent Test**: Drag one playing application and one microphone to the same hardware strip, then confirm in Windows and
Voicemeeter that both arrive there.

### Tests for User Story 2

- [X] T012 [US2] Write tests in `src/flow.rs` for the rows of "Dropping an item" in `data-model.md` that start at an application, microphone or ASIO input: what is written, what is replaced, each reason for a refusal, a route that exists, a waiting application, and that no level, volume or mute is written. An application dropped on a strip leaves its microphone alone, and the other way round

### Implementation for User Story 2

- [X] T013 [US2] Write what a drop does in `src/flow.rs`, using the existing functions of `src/sources.rs` and `src/mixer.rs`. Add setting both sides of an ASIO input to `src/mixer.rs`; the strip's input device is cleared first (depends on T012)
- [X] T014 [US2] Write dragging in `src/flow_page.rs` as in `plan.md`, Dragging: from the icon, name or connector; items that accept are marked, the label beside the mouse says what is replaced or why not; the items keep their places until the drag ends; losing Voicemeeter ends it (depends on T013)
- [X] T015 [US2] Write the connector and its list in `src/flow_page.rs`: the items of the next section with check marks, unavailable ones with the reason, usable with the keyboard. A row that would replace something names it first. It uses the same functions as dropping (depends on T013)
- [X] T016 [US2] Write page tests in `src/flow_page.rs`: a drag to a strip, to a refusing strip and to nowhere; an application that starts during a drag; the list by keyboard; an application that does not follow is reported as on the Mixer page; a refused write shows an error and the real line
- [X] T017 [US2] Run steps 4 to 6 of `specs/002-audio-flow-page/quickstart.md` with the user. **ASK FIRST**

**Checkpoint**: The user's own example works: Discord and a microphone on one strip, with a line each.

---

## Phase 5: User Story 3 - Send strips to buses and buses to devices (Priority: P3)

**Goal**: The rest of the path, in the same way.

**Independent Test**: Drag one strip to a bus and that bus to a device on the page, then confirm both on the Mixer page and in
Voicemeeter.

- [X] T018 [US3] Write tests in `src/flow.rs` for the rows of "Dropping an item" in `data-model.md` that start at a strip or bus: only that send changes, each kind of device, ASIO on A1 only, B1-B3 refuse with the reason, an unavailable device, and the warning that names the strips which lose their ASIO inputs
- [X] T019 [US3] Extend `src/flow.rs`, dragging and the connector's list in `src/flow_page.rs` to strips and buses, with page tests that include a refused write (depends on T018)
- [X] T020 [US3] Show the warning about ASIO inputs also in the connector's list of A1 in `src/flow_page.rs` and in the window for choosing its device in `src/outputs.rs`, with tests (depends on T019)
- [X] T021 [US3] Run steps 7, 8 and 10a of `specs/002-audio-flow-page/quickstart.md` with the user. **ASK FIRST**

**Checkpoint**: A complete path can be built on the page with three drags.

---

## Phase 6: User Story 4 - Set the volume of any item (Priority: P4)

**Goal**: A mute button and a slider with a moving bar on every item.

**Independent Test**: Use the mute button and slider on one item in each section and confirm the same change in the Windows
volume mixer or Voicemeeter, and nowhere else.

- [X] T022 [US4] In `src/programs.rs`, read, change and measure playback devices the way microphones are, following `research.md` 4, and extend the fake. Tests: listing, change, refusal, and that the 20 ms reading asks only for what is shown. Extend the read-only live test `live_programs`
- [X] T023 [US4] **ASK FIRST** Add and run an ignored test in `src/programs.rs` that changes the volume of one playback device that is not in use by 1%, checks that the application is notified within a second, and restores the old value even if it fails. Record the result in `specs/002-audio-flow-page/research.md`. If there is no notification, use the fallback in `plan.md`, Risks (depends on T022)
- [X] T024 [US4] Write tests in `src/sources.rs` and `src/flow.rs` for the table Volume and for `Item.Volume and mute` and `Item.Moving bar` in `data-model.md`: an application on several devices, a device by its name including one cut off by MME, each reason for no volume, unmuting does not change the volume, and the log text of `contracts/external-interfaces.md`
- [X] T025 [US4] Write in `src/sources.rs` and `src/flow.rs`: `Item.Volume and mute` and `Item.Moving bar` as defined in `data-model.md`, for an application on all its devices at once and for playback devices. A KS microphone has no volume, also on the Mixer page (depends on T022, T024)
- [X] T026 [US4] Put the mute button and slider of `src/controls.rs` on every item in `src/flow_page.rs`, with the moving bar. Unavailable ones say why and where to change it. Strips and buses use the same functions as the Mixer page. In `src/app.rs`, listen to applications and devices also while this page is shown (depends on T025)
- [X] T027 [US4] Write page tests in `src/flow_page.rs`: one item of each section by mouse and keyboard, the same value on both pages, a change from outside, a refused volume or mute that shows an error and the real value, a drag of the slider does not drag the item, and nothing is measured while the page is hidden
- [X] T028 [US4] Run steps 9, 10 and 15c of `specs/002-audio-flow-page/quickstart.md` with the user. **ASK FIRST**

**Checkpoint**: Every item can be made louder, quieter and silent where it is seen.

---

## Phase 7: User Story 5 - Remove a route (Priority: P5)

**Goal**: Select a line and remove it.

**Independent Test**: Remove one line of each kind and confirm that only that route is gone.

- [X] T029 [US5] Write tests in `src/flow.rs` for every row of "Removing a line" in `data-model.md`, including the one that is not possible, a default device that belongs to a strip, and that no level, volume or mute is written
- [X] T030 [US5] Write removing in `src/flow.rs`, and connect it to unchecking in the connector's list in `src/flow_page.rs` (depends on T029)
- [X] T031 [US5] In `src/flow_page.rs`, select a line with a click close to it; show a small button in its middle; Delete removes it and Escape ends the selection. If strips lose their ASIO inputs by this, they are named beside the button. Page tests: the nearest of two crossing lines, a click beside all lines, and a line that disappears while it is selected (depends on T030)
- [X] T032 [US5] Run step 11 of `specs/002-audio-flow-page/quickstart.md` with the user. **ASK FIRST**

**Checkpoint**: Everything that can be connected can be disconnected.

---

## Phase 8: User Story 6 - See audio moving (Priority: P6)

**Goal**: Dots along the lines that carry sound.

**Independent Test**: Play sound in one application, follow the movement to the output device, then mute its strip and confirm
where the movement stops.

- [X] T033 [US6] Write tests in `src/flow.rs` for `Line.Carries sound` in `data-model.md` with each row of `research.md` 3: it starts at once, ends within half a second, and stops after a mute but not before it
- [X] T034 [US6] Write `Line.Carries sound` as defined in `data-model.md` in `src/flow.rs` and `src/mixer.rs`, from the levels before the bars smooth them (depends on T033)
- [X] T035 [US6] Draw the dots in `src/flow_page.rs` at 30 pictures a second, only while a line carries sound and the page can be seen. Without animations in Windows, such lines are brighter and thicker. Page tests: no drawing while all is silent or hidden (depends on T034)
- [X] T036 [US6] Run steps 12, 13 and 16 of `specs/002-audio-flow-page/quickstart.md`. Measure the processor use as in `research.md` 1 and record it there. Above 10% of one core, use the fallback in `plan.md`, Risks. **ASK FIRST**

**Checkpoint**: The page shows where sound flows and where it stops.

---

## Phase 9: User Story 7 - Add an output device (Priority: P7)

**Goal**: Put a device on the page before a bus uses it.

**Independent Test**: Add a device that no bus uses, drag a bus to it, and confirm that the bus plays there.

- [X] T037 [US7] Write tests in `src/outputs.rs` and `src/flow.rs`: a device goes into `Settings.outputs` (`data-model.md`) and nothing else is written; one in use cannot be taken off; one added and unplugged stays as unavailable; nothing left to add is said so
- [X] T038 [US7] Give the window in `src/outputs.rs` a way of working without a strip or bus, for output devices, as in `plan.md`, Strips, buses and their windows. Open windows in `src/mixer_page.rs` are kept by strip, bus or neither (depends on T003, T037)
- [X] T039 [US7] Add the button "Add Output" and `Item.Take off` (`data-model.md`) to `src/flow_page.rs`, with page tests (depends on T038)
- [X] T039a [US7] Offer `Item.Take off` (`data-model.md`) in `src/flow_page.rs` also for output devices in use, clearing the buses that use them, with tests
- [X] T040 [US7] **ASK FIRST** Run steps 14 and 14a of `specs/002-audio-flow-page/quickstart.md` with the user

**Checkpoint**: Any output device can be reached from the page.

---

## Phase 10: User Story 8 - Add an application or device (Priority: P8)

**Goal**: The window of the Mixer page for adding, without choosing a strip.

**Independent Test**: Add an application that has no audio open and a microphone that no strip uses. Confirm that no route
changed, drag each to a strip, and confirm that both arrive there.

- [X] T041 [US8] Write tests in `src/outputs.rs` and `src/flow.rs` for every row of "Adding and taking off" in `data-model.md` with `Settings.inputs` and `Settings.applications.<file>.strip`: nothing is written to Voicemeeter or Windows, no strip is named, "Show here too" is not offered, an added application waits after it is dropped, and one that plays can be taken off without changing its route
- [X] T042 [US8] Extend the way of working from T038 in `src/outputs.rs` to applications, input devices and ASIO inputs (depends on T038, T041)
- [X] T043 [US8] Add the button "Add application or device" to `src/flow_page.rs`. In `src/app.rs`, check in the background whether the file of an application that is not running still exists, for the note "Missing" of `Item.Note` (`data-model.md`). Page tests: added, taken off with ×, kept after a restart (depends on T042)
- [X] T044 [US8] Run steps 3a, 15, 15a and 15c of `specs/002-audio-flow-page/quickstart.md` with the user. **ASK FIRST**

**Checkpoint**: Anything can be put on the page first and connected later.

---

## Phase 11: User Story 9 - Work on a strip or bus without leaving the page (Priority: P9)

**Goal**: The windows of the Mixer page, opened from here.

**Independent Test**: On this page, rename a strip, open the effects of a bus and choose an output device for A2. Confirm that
the windows are the same as on the Mixer page and that both pages show the result.

- [X] T045 [US9] In `src/flow_page.rs`, open the windows of `src/mixer_page.rs`: a click with either button on a name for its properties, the Fx button for the effects, and `Item.Output device` (`data-model.md`) for choosing it
- [X] T046 [US9] Write page tests in `src/flow_page.rs`: each window from both pages is open only once, a new name is on both pages, a drag that starts at a name opens nothing, B1-B3 have no device to click, and all of it by keyboard (depends on T045)
- [X] T047 [US9] Run step 15b of `specs/002-audio-flow-page/quickstart.md` with the user

**Checkpoint**: No need to go back to the Mixer page for a strip or bus.

---

## Phase 12: Polish

- [X] T048 [P] Update `specs/001-mixer-page/spec.md` FR-003 (Audio Flow can now be selected), FR-008j (warning before A1 leaves ASIO), FR-009a (strips are closed again on return) and FR-009c (no volume for KS microphones), and the note in its User Stories that the Audio Flow page is not built yet, and `docs/terminology.md` if new words are used on the page
- [X] T049 [P] Go through the page with the keyboard only, and check that no state is shown by colour alone and that every control has a name for screen readers; fix what is missing in `src/flow_page.rs`
- [X] T050 With 20 applications and all 64 sends in the fakes, check in the preview in `src/app.rs` that dragging, scrolling and dots stay smooth and that the log has no warning about slow steps
- [X] T051 Run all of `specs/002-audio-flow-page/quickstart.md` once more with the user and record the results there. **ASK FIRST**
- [X] T052 Refresh the knowledge graph in `graphify-out/graph.json` with `/graphify . --update`, as the constitution asks after each change of code or documents

---

## Dependencies & Execution Order

```text
T001 → Phase 2 → US1 → US2 → US3
                         │     ├──→ US5
                         │     └──→ US7 → US8
                         ├──→ US4 → US6
                         └──→ US9
                                    all → Polish
```

- **US1** needs all of Phase 2.
- **US4, US8 and US9** have tests that drag, so they need US2. **US5 and US7** also need strips, buses and devices from US3.
- **US6** needs the listening of T026.
- **US8** needs the window from T038.
- **US9** is last because the Mixer page already offers all of it, and small enough to be done earlier.
- The stories share `src/flow.rs` and `src/flow_page.rs`, so they are done one after another.

### What Can Run at the Same Time

- T002 and T003
- T022, any time after T001
- T048 and T049

```text
Example, after T001:
  T002 src/controls.rs    T003 src/settings.rs    T022 src/programs.rs
```

---

## Implementation Strategy

1. **First version (MVP)**: Phases 1 to 3. The page only reads, so it is safe on a working setup.
2. **Usable page**: add US2 to US5. Everything can be connected, adjusted and disconnected.
3. **Complete page**: add US6 to US9, then Polish.

Stop at each checkpoint and let the user try it. After each `/speckit-implement` run, refresh the knowledge
graph; the project's hook asks for this. Commit only when the user asks.

## Requirement Coverage

| Requirement | Tasks |
|---|---|
| FR-001 | T004, T007 |
| FR-002, FR-003, FR-005 | T005, T006, T037, T041 |
| FR-004, FR-004a | T005 to T007 |
| FR-004b, FR-004c | T045, T046 |
| FR-006 | T037 to T039 |
| FR-007 to FR-009 | T005, T006, T008 to T010 |
| FR-010 | T033 to T035 |
| FR-011 to FR-014 | T012 to T016 |
| FR-017 | T012 to T015, T018 to T020 |
| FR-015, FR-016 | T018 to T020 |
| FR-018 | T029 to T031 |
| FR-019 | T004, T015, T027, T031, T046, T049 |
| FR-020, FR-021, FR-024 | T007, T010, T016, T019, T025, T027 |
| FR-022, FR-023 | T005, T010, T012, T018, T029, T041 |
| FR-025 | T013, T024 |
| FR-026 to FR-030, FR-034 | T022 to T027 |
| FR-031 to FR-033 | T003, T012, T013, T041 to T043 |
| SC-001, SC-002, SC-009, SC-011 | T005, T010, T011 |
| SC-003, SC-004, SC-006 | T012, T017, T018, T021, T029, T032 |
| SC-005, SC-010, SC-012 | T010, T027, T028 |
| SC-007, SC-008 | T033, T036, T050 |
| SC-013, SC-014 | T041, T046, T047 |
| Knowledge graph (constitution) | T052 |
