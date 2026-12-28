# Feature Specification: Sound Fx Page

**Feature Branch**: `003-sound-fx-page` (not created; no branch hook is configured)

**Created**: 2026-12-29

**Status**: Draft, proposed kinds approved by the user 2026-12-29

**Input**: User description: "Audio Map page will be todo feature, after an usable version is running, Add
another page called Sound Fx or Sound Effect. The picture show demo of how the page look. I only know sound
effect and Equalizer but i know there are more sound settings in voicemeeter like noise gate, etc... please
research those and if you think it should fit in this page, please put it in and show me. Basically, user
can create an effect (or equalizer or other sound modification), put a name on it and it can be applied on
to input (strip) or output (bus) (the same in voicemeeter, so those can only apply for input will only
apply for input). Where to apply these setting will be decide later after a working mixer and audio flow
ready)", with a picture: [sound-fx-page-layout.png](./sound-fx-page-layout.png)

Terms are defined in [docs/terminology.md](../../docs/terminology.md). The window, sidebar and general words
are defined in [spec 001](../001-mixer-page/spec.md).

## Layout From the Picture

```text
+------------------------------------------------------------------------------+
| (title bar)                                                                  |
+------------+-----------------------------------------------------------------+
| Mixer      | [Effect] [Equalizer] [Other kinds, see below]                   |
| Audio Flow +-----------------------------------------------------------------+
| Audio Map  | [ Add Effect ]                                                  |
| Sound Fx   |   List of effects, with the name of each effect as its header.  |
|            |   Names must be unique.                                         |
+------------+-----------------------------------------------------------------+
```

- A row of buttons at the top chooses the kind. "Add Effect" and the list below belong to the chosen kind.
- Sound Fx is not in the picture's sidebar. It is added below Audio Map.
- [sound-fx-page-proposal.png](./sound-fx-page-proposal.png) shows how the finished page could look. It is a
  proposal; its names and values are examples.

## Proposed Kinds

"Other stuff that I don't know" in the picture is replaced by the kinds below. They were chosen from the
Voicemeeter Potato manual: each changes the sound, makes sense to reuse under a name, and can be
controlled by another application.

| Kind (button) | What it does | Can be used on |
|---|---|---|
| **Effect: Reverb** | Adds the echo of a room | Hardware In 1-5 |
| **Effect: Delay** | Adds repeating echoes | Hardware In 1-5 |
| **Effect: Modulation** | Makes the sound swirl or thicken (chorus, phasing) | Hardware In 1-5 |
| **Effect: Colour** | Makes a voice warmer, brighter or thinner with one point on a panel | Hardware In 1-5 |
| **Effect: Vocal Remover** | Takes the singing out of music (Voicemeeter's karaoke button) | Virtual In 2 |
| **Equalizer: 6 bands** | Makes chosen low, middle or high sounds louder or quieter | Hardware In 1-5, A1-A5, B1-B3 |
| **Equalizer: Bass, middle, treble** | A simple version with three sliders | Virtual In 1-3 |
| **Noise Gate** | Silences the input while nobody is speaking | Hardware In 1-5 |
| **Noise Remover** | Reduces steady noise such as fans, also while speaking (Voicemeeter's denoiser) | Hardware In 1-5 |
| **Compressor** | Makes quiet and loud speech closer in volume | Hardware In 1-5 |
| **Limiter** | Stops sound from going above a chosen level | All strips and buses |
| **Voice Changer** | Makes a voice higher, lower or different in character (Voicemeeter's voice modeler) | Hardware In 1-5 |

Left out, with the reason:

- Multiband compressor (C5): Voicemeeter does not list any setting that lets another application control it.
- External effects: need extra audio hardware.
- The inside of the reverb and delay, such as room size: Voicemeeter has one reverb and one delay for
  everything, and only lets other applications switch them on and off and choose memory A or B.
- Position, mono, solo, centre mute, speaker modes and speaker delay: these belong to one strip or bus and
  are not effects to reuse.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Create a named effect (Priority: P1)

As a user, I choose a kind, press its "Add" button, give it a name and set how it sounds, so I have a
setting such as "Clear voice" that I can use later.

**Why this priority**: Without it, the page is empty.

**Independent Test**: Create one item of each kind, restart the application, and confirm that all are
still there with the same names and values. Voicemeeter is not needed.

**Acceptance Scenarios**:

1. **Given** Equalizer is chosen, **When** the user presses "Add Equalizer", names it "Clear voice", changes
   two bands and saves, **Then** "Clear voice" is in the Equalizer list with those values.
2. **Given** an item called "Clear voice" exists, **When** the user names a new item "clear voice", **Then**
   it cannot be saved and the page says that the name is taken and where it is used.
3. **Given** a kind with several types, such as Effect, **When** the user presses "Add Effect", **Then** the
   user first chooses the type, such as Reverb.
4. **Given** a new item, **When** nothing has been changed yet, **Then** its values leave the sound unchanged.
5. **Given** the user is creating an item, **When** the user cancels, **Then** nothing is added.

---

### User Story 2 - Understand what a kind does (Priority: P2)

As a user who does not know audio terms, I see in plain words what each kind and setting does and where it
can be used, so I can choose without looking it up.

**Why this priority**: The user knows only effects and equalizers. The other kinds are of little use
without an explanation.

**Independent Test**: Ask someone without audio knowledge to choose the kind that silences a microphone
between sentences.

**Acceptance Scenarios**:

1. **Given** the page is open, **When** the user chooses a kind, **Then** one plain sentence says what it does.
2. **Given** an item, **When** it is shown, **Then** it says which strips and buses it can be used on.
3. **Given** a limiter set below -20 dB, **When** it is shown, **Then** it says that it can be used on strips
   only, because buses go no lower than -20 dB. **Given** one set above 0 dB, **Then** it says that buses
   treat it as 0 dB.
4. **Given** a compressor, noise gate or noise remover, **When** the user opens it, **Then** one "amount"
   slider is enough to use it, and detailed settings can be opened if there are any.

---

### User Story 3 - Find, change and delete effects (Priority: P3)

As a user, I see my items as a list with their names as headers, and can edit, rename and delete them.

**Why this priority**: Needed once there are several items.

**Independent Test**: With three items in one kind, edit one, rename one and delete one, and confirm that
nothing else changed.

**Acceptance Scenarios**:

1. **Given** several items, **When** the user chooses a kind, **Then** only the items of that kind are
   listed, each with its name as header.
2. **Given** an item, **When** the user changes a value and saves, **Then** the new value is kept. **When** the
   user cancels instead, **Then** the old value is kept.
3. **Given** an item, **When** the user renames it to a free name, **Then** only its name changes.
4. **Given** an item, **When** the user deletes it and confirms, **Then** only that item is gone.
5. **Given** a kind without items, **When** it is chosen, **Then** the page says so and points to the "Add"
   button.

### User Story 4 - Get here from a strip or bus (Priority: P2)

As a user, I press "Fx" on a strip or bus on the Mixer page, see which effects fit there, and go from that window
to the Sound Fx page to add more.

**Why this priority**: The button already exists as a placeholder and is useless until it leads somewhere.

**Independent Test**: Press "Fx" on A1, press "Add effects", and confirm that the main window shows the Sound Fx
page.

**Acceptance Scenarios**:

1. **Given** the effects window of a strip or bus is open, **When** the user presses "Add effects", **Then** the main
   window comes to the front and shows the Sound Fx page.
2. **Given** the user has saved items, **When** the effects window of a strip or bus is open, **Then** it lists the
   items that can be used there, and an item saved meanwhile appears without reopening the window.

### Edge Cases

- A name is empty or only spaces: it cannot be saved. Spaces at the start and end are removed.
- Voicemeeter is not running: the page works as usual, because it only stores the user's own items.
- The user leaves the page or closes the application with unsaved changes: the user is asked whether to
  save them.
- The settings file was edited by hand and holds a duplicate name or a value out of range: the application
  names the wrong entry and does not guess a value.
- The list is longer than the window: it scrolls, and the kind buttons and "Add" button stay visible.
- The window is too narrow for all kind buttons: they continue on a second row.

## Requirements *(mandatory)*

### Functional Requirements

**Page**

- **FR-001**: The sidebar MUST have a page called "Sound Fx" below Audio Map.
- **FR-002**: The page MUST have one button for each kind, in this order: Effect, Equalizer, Noise Gate, Noise
  Remover, Compressor, Limiter, Voice Changer. The chosen one MUST be marked, not by colour alone.
- **FR-003**: Below the buttons, the page MUST show an "Add" button named after the chosen kind and the list
  of the user's items of that kind, each with its name as header.
- **FR-004**: Each kind MUST be explained in one plain sentence, and each setting MUST have a short plain
  explanation.

**Items**

- **FR-005**: The user MUST be able to create, edit, rename and delete items. Deleting MUST ask first.
- **FR-006**: Every item MUST have a name that is unique across all kinds, ignoring upper and lower case.
- **FR-007**: Effect MUST offer the types Reverb, Delay, Modulation, Colour and Vocal Remover. Equalizer MUST
  offer the types "6 bands" and "Bass, middle, treble". The type is chosen when the item is created and
  cannot be changed afterwards.
- **FR-008**: The settings of each kind MUST be the ones Voicemeeter lets other applications control, with
  Voicemeeter's own ranges. Values outside the range MUST NOT be accepted.
- **FR-009**: A new item MUST start with values that leave the sound unchanged.
- **FR-010**: Compressor, Noise Gate and Noise Remover MUST offer one "amount" from 0 to 10. Compressor and
  Noise Gate MUST also offer Voicemeeter's detailed settings instead of the amount.
- **FR-011**: A 6-band equalizer MUST show its bands as a curve and as values, and both MUST be usable to
  change it.
- **FR-012**: Changes to an item MUST take effect only when the user saves, and MUST be dropped on cancel.
- **FR-013**: Each item MUST show where it can be used, following the table in [Proposed Kinds](#proposed-kinds)
  and the item's values. The application MUST rely on that table, not on whether Voicemeeter accepts a value.
- **FR-014**: Reverb and Delay items MUST say that they set only the amount, and that the character of the
  reverb and delay is shared and set in Voicemeeter.
- **FR-015**: Items MUST be stored in the application's settings file and kept between restarts.
- **FR-016**: Everything on the page MUST be usable with the keyboard as well as the mouse.
- **FR-017**: Creating, changing or deleting items MUST NOT change anything in Voicemeeter or Windows as long as
  applying is not part of the application.

**Effects window of a strip or bus**

- **FR-018**: The "Add effects" button in the effects window of each strip and bus (spec 001, FR-008g) MUST be changed
  from a placeholder into one that opens the Sound Fx page in the main window. The note that the page is not ready
  MUST be removed.
- **FR-019**: The effects window MUST list the user's items that can be used on that strip or bus, following FR-013.

### Required Task

`tasks.md` of this feature MUST contain a task for FR-018 and FR-019: update the placeholder button marked
`TODO(SOUND_FX_PAGE)` in `src/effects.rs`, list the user's items there, and test both.

### Out of Scope

- TODO(APPLY_SOUND_FX): applying an item. To be specified after the Mixer and Audio Flow pages work. What is
  already decided:
  - Items are switched on and off in the effects window of the strip or bus (user, 2026-12-29).
  - Items can be applied to strips and buses.
  - An item can only be applied where Voicemeeter has that setting, as in the table above.
- Hearing an item while editing it. This depends on applying.
- The kinds listed as left out under [Proposed Kinds](#proposed-kinds).
- Combining several kinds under one name.
- Ready-made items, and importing, exporting or sharing items.
- Reading the current sound settings of a strip or bus into a new item.
- Processing audio in the application. All sound changes are made by Voicemeeter.
- Voicemeeter Banana and Standard.

### Key Entities

- **Item**: a named sound setting. Has a unique name, a kind, a type if the kind has several, and values.
- **Kind**: Effect, Equalizer, Noise Gate, Noise Remover, Compressor, Limiter or Voice Changer. Decides
  which settings an item has and where it can be used.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: A user can create, name and save a simple item, such as a noise remover, within 30 seconds.
- **SC-002**: At least 4 of 5 people without audio knowledge pick the right kind for "silence my microphone while I
  am not speaking" from the page alone.
- **SC-003**: After a restart, every item has exactly the name and values it was saved with.
- **SC-004**: Two items never have the same name.
- **SC-005**: For every kind and type, the places shown match where Voicemeeter Potato has that setting.
- **SC-006**: Using the page leaves every setting in Voicemeeter and Windows unchanged.
- **SC-007**: With 100 items, choosing a kind shows its list without a noticeable wait (under 0.2 seconds).

## Assumptions

- The page is called "Sound Fx", the first of the two names the user gave and the shorter one.
- Each kind has its own button, because one "Other" button would hide what is available.
- One item holds one kind. A strip has one of each kind in Voicemeeter, so several items can later work
  together on it, for example a noise gate and an equalizer.
- Names are unique across all kinds, not only within one, so that a name always means one item when applying.
- The 6-band equalizer is not offered for Virtual In 1-3, because Voicemeeter has only bass, middle and treble
  there. On a bus, an equalizer will treat all channels the same.
- The vocal remover works on Virtual In 2 only, because Voicemeeter has the karaoke button only there.
- Reverb and Delay are heard only on buses that take them back from Voicemeeter's shared effects. The
  specification for applying must cover this, and the case where C5 replaces the delay.
- Voicemeeter 3.1.3.4 accepts these settings even on strips where they have no controls, such as a noise gate
  on a virtual strip (checked on 2026-12-29 by reading only). It gives no sign that they have no effect there.
- Equalizers and compressors can make sound louder. The specification for applying must protect ears and
  speakers when an item is switched on (constitution, Principle I).
- Planning must confirm Voicemeeter's exact ranges and filter shapes against the installed version. The
  manual gives two different equalizer ranges: -12 to +12 dB for other applications and -36 to +18 dB
  in its own window. The first is used.
- Build order: Mixer, Audio Flow, Sound Fx, applying Sound Fx, then Audio Map. The user fixed only that
  applying comes after Mixer and Audio Flow, and Audio Map after a usable version.

## References

- [VB-Audio: Voicemeeter Potato user manual 3.1.3.4, December 2026](https://vb-audio.com/Voicemeeter/VoicemeeterPotato_UserManual.pdf):
  pages 21-28 (strip effects), 33-34 (bus equalizer), 39-43 (reverb, delay, C5), 78-81 (settings that other
  applications can control)
