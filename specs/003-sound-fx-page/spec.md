# Feature Specification: Sound Fx Page

**Feature Branch**: `003-sound-fx-page`

**Created**: 2026-12-29

**Status**: Draft. Proposed kinds approved by the user 2026-12-29. Applying added 2026-12-30

**Input**: User description: "Audio Map page will be todo feature, after an usable version is running, Add
another page called Sound Fx or Sound Effect. The picture show demo of how the page look. I only know sound
effect and Equalizer but i know there are more sound settings in voicemeeter like noise gate, etc... please
research those and if you think it should fit in this page, please put it in and show me. Basically, user
can create an effect (or equalizer or other sound modification), put a name on it and it can be applied on
to input (strip) or output (bus) (the same in voicemeeter, so those can only apply for input will only
apply for input). Where to apply these setting will be decide later after a working mixer and audio flow
ready)", with a picture: [sound-fx-page-layout.png](./sound-fx-page-layout.png)

**Added on 2026-12-30**: The Mixer and Audio Flow pages work, so the user moved on to this feature. How items are applied
was proposed to them as: "the Fx button on a strip or bus shows my saved effects that fit it, click to turn on/off".
They agreed: "the sound fx is just like a page to save config but not apply them, the fx page is where bus/strip get
applied the setting". Here, the *Sound Fx page* is the page in the sidebar, and the *effects window* is what the Fx button
opens. The user also chose that switching off brings back what Voicemeeter had before, that they pick the buses for
reverb and delay, and that changes are heard while editing.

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
| **Effect: Colour** | Makes a voice warmer, brighter or thinner | Hardware In 1-5 |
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

---

### User Story 5 - Switch an effect on and off (Priority: P2)

As a user, I press "Fx" on a strip or bus and click one of my effects to switch it on there, and click it again to
switch it off, so I hear it without opening Voicemeeter.

**Why this priority**: Without it, the page only stores values and nothing can be heard. It comes after User Story 1,
because there must be an effect to switch on.

**Independent Test**: Switch "Clear voice" on for Hardware In 1 and compare its equalizer in Voicemeeter with the item.
Switch it off and compare again. Nothing else in Voicemeeter changed.

**Acceptance Scenarios**:

1. **Given** the effects window of Hardware In 1 lists "Clear voice", **When** the user switches it on, **Then** it is
   heard within 1 second, Voicemeeter's window shows its values, and the list marks it as on.
2. **Given** "Clear voice" is on, **When** the user switches on "Radio voice" of the same kind, **Then** "Radio voice"
   replaces it, and only "Radio voice" is marked as on.
3. **Given** an equalizer is on, **When** the user switches on a noise gate, **Then** both are on.
4. **Given** an item is on, **When** one of its values is changed in Voicemeeter, **Then** within 1 second the list says
   that it was changed there, and the application writes nothing.
5. **Given** an item is on in two places, **When** the user moves one of its sliders on the Sound Fx page, **Then** the
   change is heard in both places at once. **When** the user saves, **Then** it stays. **When** the user cancels instead,
   **Then** both places have the saved values again.
6. **Given** an item is on, **When** the user deletes it, **Then** the question names the strips and buses that use it,
   and after "yes" it is switched off there first.
7. **Given** an item that makes the sound much louder, **When** it is switched on or off, **Then** the sound rises
   gradually and never jumps.
8. **Given** a strip whose equalizer the user had set by hand in Voicemeeter, **When** the user switches on "Clear voice",
   then "Radio voice", and then switches that off, **Then** the strip has the equalizer that was set by hand again.
9. **Given** an item was changed in Voicemeeter while it was on, **When** the user switches it off, **Then** the values
   made in Voicemeeter stay.

---

### User Story 6 - Choose where reverb and delay are heard (Priority: P3)

As a user, I switch on a reverb for my microphone and hear it where I want it, without knowing that Voicemeeter needs a
second setting on each bus.

**Why this priority**: Only two of the types need it, but without it they are silent.

**Independent Test**: In Voicemeeter, turn the reverb return of all buses down. Switch on a Reverb item for a strip and
follow only what the application says until it is heard on one bus and not on another.

**Acceptance Scenarios**:

1. **Given** a Reverb item is switched on in the effects window of a strip, **Then** the window shows all 8 buses below it,
   each with a switch for playing the reverb. While none is on, it says that the reverb cannot be heard yet.
2. **Given** that list, **When** the user reads it, **Then** it says that a chosen bus plays the reverb of every strip that
   uses it, also of strips that are not sent to that bus.
3. **Given** the user switches A1 on in that list, **Then** the reverb is heard on A1 only, and the effects windows of all
   strips with a Reverb item show the same choice.
4. **Given** the effects window of a bus, **When** the user moves its Reverb slider to 5, **Then** that bus plays the reverb
   with half the amount, and the window of a strip with a Reverb item shows that bus as switched on.
5. **Given** a Delay item, **When** the user looks at it on the page or in the effects window, **Then** it says that
   it is silent while all echoes of Voicemeeter's delay are off or its C5 compressor takes the delay's place, and that
   both are set in Voicemeeter.

### Edge Cases

- A name is empty or only spaces: it cannot be saved. Spaces at the start and end are removed.
- Voicemeeter is not running: the page works as usual, because it only stores the user's own items. In the effects
  windows, items cannot be switched on or off, and the window says why.
- An item that is on is changed while Voicemeeter is not running: this is possible. Afterwards Voicemeeter still has the
  old values, so the item is shown as changed there. Nothing is written until the user switches it. It cannot be deleted
  until Voicemeeter runs, because it must be switched off first; the page says so.
- Voicemeeter loads other settings or is reset: items whose values are no longer there are shown as changed.
- An item is changed so that it no longer fits where it is on, such as a limiter below -20 dB on a bus: before saving,
  the page names those places, and saving switches it off there. While it is being edited, such a value is not sent there.
  Without Voicemeeter, such a change cannot be saved, because the item must be switched off first; the page says so.
- Voicemeeter ignores or refuses one of an item's values: an error names the item and the place, and the list shows what
  Voicemeeter really has.
- The application closes unexpectedly while an item that is on is being edited: Voicemeeter keeps the unsaved values. After
  the next start, the item is shown as changed there. The same happens if the user starts the application a second time,
  which closes the first one without a question. If it closes while an item is being switched off, the values to bring
  back are still stored.
- The user edits an item that is not on anywhere, or creates a new one: nothing is heard, and the page says that switching
  it on with the Fx button of a strip or bus lets the user hear it while editing.
- The user leaves the page or ends the application with unsaved changes: the user is asked whether to
  save them. Hiding the window in the tray with × loses nothing and does not ask ([spec 004](../004-system-tray/spec.md)).
  If the user chose that × ends the application, it asks ([spec 005](../005-settings-window/spec.md)).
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
- **FR-012**: Changes to an item MUST be kept only when the user saves, and MUST be dropped on cancel. Where the item is
  on, a change MUST be heard while the user makes it, and cancelling MUST bring back the saved values there.
- **FR-012a**: The Sound Fx page MUST NOT have a way to switch an item on for a strip or bus. That is done in the effects
  window.
- **FR-013**: Each item MUST show where it can be used, following the table in [Proposed Kinds](#proposed-kinds)
  and the item's values. The application MUST rely on that table, not on whether Voicemeeter accepts a value.
- **FR-014**: Reverb and Delay items MUST say that they set only the amount, and that the character of the
  reverb and delay is shared and set in Voicemeeter. Delay items MUST also say that they are silent while all echoes of
  Voicemeeter's delay are off or its C5 compressor takes the delay's place.
- **FR-014a**: Each item MUST show the names of the strips and buses where it is on.
- **FR-015**: Items MUST be stored in the application's settings file and kept between restarts.
- **FR-016**: Everything on the page MUST be usable with the keyboard as well as the mouse.
- **FR-017**: Creating an item, and changing or deleting one that is not on anywhere, MUST NOT change anything in
  Voicemeeter or Windows.

**Effects window of a strip or bus**

- **FR-018**: The "Add effects" button in the effects window of each strip and bus (spec 001, FR-008g) MUST be changed
  from a placeholder into one that opens the Sound Fx page in the main window. The note that the page is not ready
  MUST be removed.
- **FR-019**: The effects window MUST list the user's items that can be used on that strip or bus, following FR-013,
  grouped by kind. Each MUST have a switch that shows whether it is on, not by colour alone.

**Applying**

- **FR-020**: Switching an item on MUST set its values on that strip or bus in Voicemeeter and change no other setting
  there, except what Reverb and Delay need (FR-027).
- **FR-020a**: Switching an item off MUST bring back the values that Voicemeeter had there before the user switched on an
  item of that kind. Replacing one item by another MUST NOT change what is brought back, unless the first one is shown as
  changed in Voicemeeter: then the values the user made there are brought back. These values MUST be kept in the
  settings file, so that they survive a restart.
- **FR-021**: Several items of different kinds MUST be able to be on together on one strip or bus, but only one of each
  kind. Effect types count as kinds of their own here, so a Reverb and a Colour can be on together. Switching on a
  second one of the same kind MUST replace the first.
- **FR-022**: An item MUST be shown as on only while Voicemeeter has its values. If they differ, it MUST be shown as
  changed in Voicemeeter, with a way to set it again and a way to switch it off. Switching it off then MUST leave
  Voicemeeter's values as they are, because the user made them. Differences MUST show within 1 second.
- **FR-023**: Which item was switched on where MUST be kept in the settings file. The application MUST NOT write any of it
  to Voicemeeter by itself, not at the start, after reconnecting or when Voicemeeter's values change.
- **FR-024**: Editing, saving and cancelling (FR-012) MUST write only where the item is on. Where it is shown as changed in
  Voicemeeter, they MUST leave Voicemeeter's values alone.
- **FR-025**: Deleting an item that is on MUST name the places beforehand and switch it off there. Renaming MUST NOT
  change anything in Voicemeeter.
- **FR-026**: When switching on, switching off, editing or cancelling raises a level by more than 6 dB, the application MUST
  raise it gradually over 0.3 seconds. This includes equalizer bands, the compressor's amount and gains, and a limiter that
  is taken away. An equalizer band that makes sound louder MUST be lowered before it jumps to another frequency or shape.
  The application MUST NOT unmute anything or move a volume slider. Removing a cut or a noise gate can bring back sound
  at once, but never louder than without the effect.
- **FR-027**: Switching on a Reverb or Delay item MUST also switch on Voicemeeter's shared reverb or delay. Switching it off
  MUST leave the shared one on while another strip uses it.
- **FR-027a**: While a Reverb or Delay item is on, the effects window of the strip MUST show all 8 buses with a switch for
  each that decides whether that bus plays the reverb or delay, as Voicemeeter reports it. No bus MUST be chosen that the
  user has not chosen. The window MUST say that the choice counts for all strips, and MUST warn while no bus is chosen.
  When the last Reverb or Delay item is switched off or deleted, each bus the user switched there MUST get back what it had
  before, unless it was changed in Voicemeeter since. The choice returns when an item of that type is switched on again, and
  is forgotten when the last saved item of that type is deleted.
- **FR-027b**: The effects window of every bus MUST show a slider from 0 to 10 for the reverb and one for the delay that the
  bus plays, as Voicemeeter reports them, also while no item is on. It MUST say that they come from all strips together, and
  MUST say so while no strip sends anything. What is set while a Reverb or Delay item is on counts as the choice of FR-027a;
  what is set without one stays, as with the knob in Voicemeeter.
- **FR-028**: The "Fx" button of a strip or bus on the Mixer and Audio Flow pages MUST show whether an item is on there, not
  by colour alone, and name the items in its tooltip.
- **FR-029**: Every value written MUST be logged with its old and new value.

### Required Task

`tasks.md` of this feature MUST contain a task for FR-018 and FR-019: update the placeholder button marked
`TODO(SOUND_FX_PAGE)` in `src/effects.rs`, list the user's items there with their switches, and test all of it.

### Out of Scope

- Switching items on and off from the Sound Fx page. This is done in the effects window of the strip or bus (user,
  2026-12-29).
- Switching items by shortcut, by time or when an application starts.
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
- **Use**: an item that the user switched on for one strip or bus. It is on, or changed in Voicemeeter. It knows the values
  to bring back.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: A user can create, name and save a simple item, such as a noise remover, within 30 seconds.
- **SC-002**: At least 4 of 5 people without audio knowledge pick the right kind for "silence my microphone while I
  am not speaking" from the page alone.
- **SC-003**: After a restart, every item has exactly the name and values it was saved with.
- **SC-004**: Two items never have the same name.
- **SC-005**: For every kind and type, the places shown match where Voicemeeter Potato has that setting.
- **SC-006**: Creating items, and changing or deleting items that are not on, leaves every setting in Voicemeeter and
  Windows unchanged.
- **SC-007**: With 100 items, choosing a kind shows its list without a noticeable wait (under 0.2 seconds).
- **SC-008**: From the Mixer page, a saved item is switched on with 2 clicks and heard within 1 second.
- **SC-009**: Switching an item changes only the settings of its kind on that strip or bus, for every kind and place.
- **SC-010**: No switch raises a level setting by more than 6 dB at once.
- **SC-011**: A change made in Voicemeeter to an item that is on is shown within 1 second.
- **SC-012**: After switching any item on and off, every value on that strip or bus is what it was before.
- **SC-013**: A change to an item that is on is heard within 0.2 seconds while the user makes it, apart from the gradual
  rise of FR-026.

## Assumptions

- The page is called "Sound Fx", the first of the two names the user gave and the shorter one.
- Each kind has its own button, because one "Other" button would hide what is available.
- One item holds one kind. A strip has one of each kind in Voicemeeter, so several items can work
  together on it, for example a noise gate and an equalizer.
- Names are unique across all kinds, not only within one, so that a name always means one item when applying.
- The 6-band equalizer is not offered for Virtual In 1-3, because Voicemeeter has only bass, middle and treble
  there. On a bus, an equalizer will treat all channels the same.
- The vocal remover works on Virtual In 2 only, because Voicemeeter has the karaoke button only there.
- Reverb and Delay are heard only on buses that take them back from Voicemeeter's shared effects (Potato manual, page 39).
  A bus takes back the reverb of all strips together, so it also plays that of strips that are not sent to it.
- A chosen bus takes back the full reverb or delay, so that only the item's amount decides how much is heard. A bus that
  already takes back less in Voicemeeter counts as chosen and keeps its amount. Tested on 2026-12-30: full brings the
  reverb back about as loud as the sound itself.
- Voicemeeter's denoiser knob switches off the voice modeler (manual, page 26). Tested on 2026-12-30: both can be on
  together if the voice modeler is switched on again afterwards. The application does that.
- A Delay item is silent until at least one echo is on in Voicemeeter's own delay settings, which other applications
  cannot change.
- The application cannot know whether C5 replaces the delay, because Voicemeeter has no setting that tells it. So it says so
  beside each Delay item.
- Voicemeeter 3.1.3.4 accepts these settings even on strips where they have no controls, such as a noise gate
  on a virtual strip (checked on 2026-12-29 by reading only). It gives no sign that they have no effect there.
- Equalizers and compressors can make sound louder, so FR-026 raises levels gradually. How loud the result is stays the
  user's choice, within Voicemeeter's ranges.
- The manual gives two different equalizer ranges: -12 to +12 dB for other applications and -36 to +18 dB
  in its own window. The first is used.
- Build order: Mixer, Audio Flow, Sound Fx with applying, then Audio Map. The user fixed only that
  applying comes after Mixer and Audio Flow, and Audio Map after a usable version.

## References

- [VB-Audio: Voicemeeter Potato user manual 3.1.3.4, December 2026](https://vb-audio.com/Voicemeeter/VoicemeeterPotato_UserManual.pdf):
  pages 21-28 (strip effects), 33-34 (bus equalizer), 39-43 (reverb, delay, C5), 78-81 (settings that other
  applications can control)
