# Feature Specification: Mixer Page

**Feature Branch**: `001-mixer-page`

**Created**: 2026-12-28

**Status**: Clarified 2026-12-28, amended 2026-12-29 after planning and analysis

**Input**: User description: "mixer page will be like the picture, other page will be provided once
available", with a hand-drawn sketch: [mixer-page-sketch.jpg](./mixer-page-sketch.jpg)

Terms are defined in [docs/terminology.md](../../docs/terminology.md).

## Layout From the Sketch

```text
+--------------------------------------------------------------+
| App title                                        [_] [ ] [X] |
+-----------+-----------+-------+-------+-------+-------+------+
| Mixer     | (empty)   | Bus 1 | Bus 2 | ..... | Bus 8 |      |
| AudioFlow +-----------+-------+-------+-------+-------+      |
| AudioMap  | Strip 1   |       |       |       |       |      |
|           | Strip 2   |       |       |       |       |      |
|           | ...       |       |       |       |       |      |
|           | Strip 8   |       |       |       |       |      |
+-----------+-----------+-------+-------+-------+-------+------+
```

- Top: a title bar with the application title, and minimise, maximise and close on the right.
- Left: a sidebar with the pages Mixer, AudioFlow and AudioMap, in that order.
- Main area: a grid with one row per strip, one column per bus, and an empty top-left corner.
- "Mixer Page" in the circle is read as a caption for the sketch, not as something on screen.
- The sketch leaves the cells and headings mostly empty. Their contents were settled afterwards (see
  [Clarifications](#clarifications)).

## Clarifications

### Session 2026-12-28

- Q: What goes in each cell where a strip and a bus cross? → A: An on/off button plus a fader for that
  strip's level in that bus.
- Q: What goes in the strip and bus headings? → A: Name, mute and overall level, plus the output
  device on buses A1-A5.
- Q: Which wording can be changed? → A: The general words, and the name of each strip and bus.
  Renaming a strip or bus also renames it in Voicemeeter and renames its Windows audio device.
- Q: Which Windows devices are renamed? → A: Only Voicemeeter's own virtual devices, never physical ones.
- Q: If Windows names are reset, is the user's name applied again automatically? → A: Yes. Voicemeeter's names
  have priority: Windows follows them while the application is open, and catches up when it is opened
  (changed by the user on 2026-12-29; first answer: no).

### Session 2026-12-29

- Q: How should the controls look? → A: Like Wave Link's mixer: green sliders with a speaker icon as the
  button beside each. The crossed-out speaker means off in a cell and muted in a heading.
- Q: Which headings have a slider? → A: Strips and buses. A cell's slider is the strip's level in that bus,
  not the bus's own level.
- Q: What does a cell look like? → A: Empty while its strip is not sent to its bus. A click on the cell turns the
  send on or off. The speaker icon mutes: the send is off, but the cell stays visible in red. Voicemeeter has
  no such state, so the application remembers it until it closes.
- Q: How are levels shown? → A: As a percentage of the range from -60 to +12 dB, evenly spread over the decibels,
  so 0 dB is 83%. A double-click on a slider resets it to 0 dB.
- Q: What does a right-click on the name of a strip or bus do? → A: It opens a window with its name and the bit depth and
  sample rate of its Voicemeeter device in Windows. The choices are those of the Windows sound panel, read
  when the window opens and not repeatedly.
- Q: How is the output device of A1-A5 chosen? → A: A right-click on the device's name, or on "None", opens a window
  with the sections ASIO, WDM, KS and MME, as in Voicemeeter but with ASIO first. ASIO is greyed out for A2-A5. Only the names react to
  a right-click, not the rest of the heading. Sections can be folded, and a search finds devices by name.
- Q: How does a microphone on an ASIO device reach a strip? → A: The window of A1 has Voicemeeter's "Patch ASIO Inputs
  to Strips" for strips 1-5, left and right.
- Q: What if the application is started twice? → A: The new one closes the old one, so that two never control
  Voicemeeter at the same time.
- Q: Does a strip's slider move the sliders of its cells? → A: No. Each stays where the user put it. What is
  heard in a bus is the strip's level plus the cell's, as in Wave Link, limited to +12 dB.
- Q: Where are bit depth and sample rate shown? → A: Also in every strip and bus heading. They are read at start
  and again when Windows reports a change, not repeatedly.
- Q: What does the mouse wheel move? → A: Headings and cells together, wherever the mouse is on the page. If
  everything fits, nothing moves.
- Q: How is sound shown? → A: Inside every slider a bright bar moves with the sound that passes, like the meters
  in Voicemeeter, on the same scale as the slider.
- Q: What plays into a strip? → A: Each strip can be opened to show its microphone or ASIO inputs and its applications, each with
  a volume slider, and a button to add more, also by the file of an application. Applications that already play into the
  strip are listed by themselves. All strips are closed when the page opens. The rules are those of the
  Audio Flow page (spec 002).
- Q: Can strips and buses have icons? → A: Yes, chosen in the window with the name: common ones as in Wave Link, such as
  microphone, music, browser, voice chat and game, each in its own colour. They come from the icon set the application already uses.
- Q: Can strips and buses be put in another order? → A: Yes, by dragging their headings, for example strip 8 above
  strip 2 or bus 7 right after bus 1. The order is the application's own; Voicemeeter's stays as it is.
- Q: What is in the top left corner? → A: The word "Mixes", on the background of the application.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - See the whole mixer at a glance (Priority: P1)

As a Voicemeeter Potato user, I open the application and see every strip, every bus and which strip
goes to which bus in one grid, so I can understand my routing without reading rows of small buttons
in Voicemeeter.

**Why this priority**: The grid is the page. Everything else on it depends on it being correct.

**Independent Test**: With Voicemeeter Potato running, compare the grid with Voicemeeter's window:
names, order and all 64 routing states match.

**Acceptance Scenarios**:

1. **Given** Voicemeeter Potato is running, **When** the user opens the application, **Then** the
   Mixer page is shown with 8 strip rows and 8 bus columns arranged as in the sketch.
2. **Given** strip 1 is sent to A1 and B1 in Voicemeeter, **When** the grid is shown, **Then** in the
   strip 1 row exactly the A1 and B1 cells are shown as on.
3. **Given** a strip is named "Game" in Voicemeeter, **When** the grid is shown, **Then** its row is
   called "Game" and also shows its Voicemeeter position, "Virtual In 1".
4. **Given** the grid is shown, **When** routing is changed in Voicemeeter's own window, **Then** the
   matching cell changes within 1 second.

---

### User Story 2 - Route and balance from the grid (Priority: P2)

As a user, I use the cell where a strip and a bus cross to send that strip to that bus or stop sending
it, and to set how loud it is there, so each bus can have its own balance.

**Why this priority**: It turns the page from a display into a mixer, but needs the grid first.

**Independent Test**: Use the button and fader in any cell and confirm that only that send and that
level change in Voicemeeter.

**Acceptance Scenarios**:

1. **Given** a cell is off, **When** the user clicks its button, **Then** that send turns on in Voicemeeter
   and the cell shows as on.
2. **Given** a cell is on, **When** the user clicks its button, **Then** that send turns off and no other send
   changes.
3. **Given** Voicemeeter does not accept a change, **When** the user uses a cell, **Then** an error
   is shown and the cell shows Voicemeeter's actual state.
4. **Given** strip 1 is sent to A1 and B1, **When** the user lowers the fader in the strip 1 / A1 cell,
   **Then** strip 1 gets quieter in A1 and stays the same in B1.
5. **Given** a cell is muted, **When** the user moves its fader, **Then** the level is stored for that
   cell and the send stays off.

---

### User Story 3 - Control a whole strip or bus from its heading (Priority: P3)

As a user, I can mute a strip or bus, set its overall level and choose where A1-A5 play, from its
heading, so I don't have to switch to Voicemeeter for everyday changes.

**Why this priority**: These are the most common controls after routing, but the grid is useful
without them.

**Independent Test**: Use each heading control on one strip and one bus and confirm the same change in
Voicemeeter.

**Acceptance Scenarios**:

1. **Given** a strip is not muted, **When** the user mutes it, **Then** it is muted in Voicemeeter and
   its heading shows it as muted.
2. **Given** a bus, **When** the user moves its level, **Then** the bus level changes in Voicemeeter and
   the levels in its cells stay the same.
3. **Given** bus A1, **When** the user picks another output device, **Then** A1 plays on that device.
4. **Given** buses B1-B3, **When** their headings are shown, **Then** no output device choice is shown.

---

### User Story 4 - Rename a strip or bus everywhere (Priority: P4)

As a user, I rename a strip or bus once and the same name appears in the application, in Voicemeeter
and in Windows, so I can pick "Game" as a device in any program instead of "Voicemeeter AUX Input".

**Why this priority**: Very convenient, but the page works with existing names. It also reaches outside
Voicemeeter, so it is safer to add once the rest works.

**Independent Test**: Rename one virtual strip, then check its name in the application, in
Voicemeeter's window and in the Windows sound settings.

**Acceptance Scenarios**:

1. **Given** Virtual In 2, **When** the user renames it to "Game", **Then** it is called "Game" on the
   page and in Voicemeeter, and its Windows playback device is called "Game".
2. **Given** bus B1, **When** the user renames it to "Stream", **Then** its Windows recording device is
   called "Stream".
3. **Given** a strip or bus uses a physical device, such as a microphone or headphones, **When** the
   user renames it, **Then** the physical device keeps its Windows name.
4. **Given** Windows refuses the new name, **When** the user renames a strip, **Then** the new name is
   kept in Voicemeeter and the user is told that the Windows name did not change, and why.
5. **Given** a device's Windows name was reset, for example by a driver update, **When** the user opens the
   application, **Then** Windows gets the name from Voicemeeter again within 5 seconds.
6. **Given** a renamed strip, **When** the user clears its name, **Then** the Voicemeeter position name
   is shown again and the Windows device gets its original name back.
7. **Given** the application is open, **When** a strip or bus is renamed in Voicemeeter's own window, **Then** its
   Windows device gets the same name within 5 seconds. **Given** it was closed, **Then** this happens after it is
   opened.

---

### User Story 5 - Change the general words (Priority: P5)

As a user, I can change the general words the application uses, so it matches the words I think in, such
as "Channel" and "Mix" instead of "Strip" and "Bus".

**Why this priority**: The page is fully usable with the default words.

**Independent Test**: Change the words, restart the application, and check that the new words are used
on the whole page.

**Acceptance Scenarios**:

1. **Given** the default words, **When** the user changes "Strip" to "Channel", **Then** every place on
   the page that said "Strip" says "Channel".
2. **Given** changed words, **When** the application is restarted, **Then** the change is kept.
3. **Given** changed words, **When** the user restores the defaults, **Then** the original words return.

### Edge Cases

- Voicemeeter is not running, or closes while the page is open: the grid is replaced by a clear
  disconnected message, nothing can be changed, and the grid returns by itself when Voicemeeter
  starts.
- Voicemeeter Banana or Standard is running: the page says that edition is not supported yet.
- Voicemeeter refuses the connection, for example because it accepts only 4 connected programs: the page
  says so in place of the grid.
- The window is too narrow for 8 buses: the bus columns scroll sideways and the strip names stay
  visible. Too short for 8 strips: the rows scroll and the bus names stay visible.
- A name is too long for its row or column: it is visibly shortened, the full name can still be read,
  and the Voicemeeter position stays visible.
- The same send is changed in Voicemeeter and in the application at almost the same time: the cell
  ends up showing Voicemeeter's state.
- The user empties a general word: the default word is used.
- Another program finds its audio device by name and loses it after a rename: the user is warned about
  this before the first Windows rename.
- Two strips or buses are given the same name: this is allowed, and the Voicemeeter position tells them
  apart on the page. The user is warned that their Windows devices will look alike.
- The chosen output device is unplugged: the heading shows the device as unavailable.
- A strip's virtual device does not exist, for example because the VAIO Extension is not installed: the
  strip is renamed in Voicemeeter only, without an error.

## Requirements *(mandatory)*

### Functional Requirements

**Window and pages**

- **FR-001**: The window MUST have a title bar with the application title and working minimise,
  maximise and close controls, placed as in the sketch. Since [spec 004](../004-system-tray/spec.md), close hides the window in the tray;
  "Exit" there ends the application. Since [spec 005](../005-settings-window/spec.md), the user can choose that close ends it.
- **FR-002**: The sidebar MUST list Mixer, Audio Flow, Audio Map, Sound Fx, Hotkeys ([spec 006](../006-hotkeys-page/spec.md)) and Mic Tray ([spec 007](../007-mic-tray-page/spec.md)) in that order
  and mark the current page. Mixer MUST be the page shown at start.
- **FR-003**: Mixer, Audio Flow, Sound Fx, Hotkeys and Mic Tray MUST be selectable. Audio Map MUST be visible but not selectable until
  it is built. TODO(AUDIO_MAP): Audio Map is specified after a usable version is running.

**Grid**

- **FR-004**: The Mixer page MUST show one row for each of the 8 strips and one column for each of the
  8 buses, arranged as in the sketch, in Voicemeeter's order until the user changes it (FR-004a).
- **FR-004a**: The user MUST be able to move a strip or bus to any other place by dragging its heading, and with Alt
  and the arrow keys. While it is dragged, the page MUST show where it would go. Its cells move with it, and its number
  and position name stay the same. Dropping it outside the grid changes nothing. The order MUST be saved, and MUST NOT
  change anything in Voicemeeter.
- **FR-005**: Each strip and bus MUST show the name set in Voicemeeter, or its Voicemeeter position if
  no name is set. The position (Hardware In 1-5, Virtual In 1-3, A1-A5, B1-B3) MUST always be shown.
- **FR-006**: Each cell MUST show whether its strip is sent to its bus, and MUST let the user turn that
  send on and off by clicking the cell. A cell that is off is empty. A cell MUST also have a mute button, which
  turns the send off and keeps the cell visible as muted, until it is unmuted, removed, or turned on in
  Voicemeeter. The states MUST NOT be distinguished by colour alone.
- **FR-007**: Each cell that is on or muted MUST contain a fader for that strip's level in that bus, showing its value as
  a percentage of the range from -60 to +12 dB. Moving it MUST NOT change the strip's level in any other bus, or turn the send on or off.
- **FR-008**: Each strip and bus heading MUST contain its name, a mute control and its overall level as
  the same percentage. The headings of A1-A5 MUST also show the output device. A right-click on it MUST open a window
  that lists the devices Voicemeeter offers by kind (ASIO, WDM, KS, MME), marks the one in use, and lets the user choose
  another one or none. ASIO devices MUST be greyed out for A2-A5. Voicemeeter's own ASIO devices MUST NOT be listed. B1-B3 MUST NOT offer an output device.
- **FR-008i**: The sections of the device window MUST fold up and down. A search MUST show only devices with the entered
  text in their name, in any case and also from folded sections.
- **FR-008j**: While A1 plays on an ASIO device, its window MUST show, below that device, which ASIO input the left and right channel of
  Hardware In 1-5 hear. Each click MUST go to the next one: 1, 2, none, as in Voicemeeter. An input Voicemeeter does not accept MUST end in
  an error and the reported value. While a strip uses an ASIO input, the window MUST name the strips that lose theirs if
  A1 gets another kind of device.
- **FR-008a**: A double-click on a fader MUST reset it to 0 dB.
- **FR-008c**: The faders of strips, cells and buses MUST NOT move each other. A strip's level in a bus is the
  sum of the strip's and the cell's fader in dB. The positions MUST survive a restart, and restoring them MUST
  NOT change any level in Voicemeeter.
- **FR-008b**: A right-click on the name of a strip or bus, but not on the rest of its heading, MUST open a window in which the user can change its name
  and the default format (bit depth and sample rate) of its Voicemeeter device in Windows. The window MUST offer
  only formats the device supports, MUST read them only when it opens, and MUST change the format only when the
  user applies it.
- **FR-008k**: A format applied in that window MUST be saved, also if it is the one already in use. When the device has
  another format later, whatever changed it and also if that happened while the application was closed, the application
  MUST set the saved one again. It MUST NOT do this for a format the user never applied, or while Voicemeeter is not
  running. A refusal MUST be reported once and not tried repeatedly.
- **FR-008l**: The window MUST have a button "Show VAIO Control Panel" that opens the control panel of Voicemeeter's
  driver at the device of that strip or bus, as Voicemeeter does.
- **FR-008m**: The window MUST show the buffer of the strip's or bus's virtual device and offer Voicemeeter's sizes for it. It
  MUST say that a strip and a bus share it and that a change restarts Voicemeeter. A change happens only when the user
  applies it and MUST be saved. After the restart, all settings of Voicemeeter MUST be the same as before; until then the
  page MUST NOT show or change any. If they cannot be brought back, the user MUST be told where the backup is.
- **FR-008n**: If Voicemeeter has another buffer than the one saved here, the application MUST say so when it opens and in
  the window. It MUST NOT restart Voicemeeter by itself.
- **FR-008d**: Each strip and bus heading MUST show the bit depth and sample rate of its Voicemeeter device in
  Windows, and follow a change within 1 second.
- **FR-008e**: Each strip, bus and cell that is on MUST show how loud it is, after its fader, at least 20 times a
  second. Muted ones show nothing.
- **FR-008f**: A switch at the bottom of the sidebar MUST choose whether the graphics card draws the window. It is on
  by default, is remembered, and applies from the next start; until then the page says so.
- **FR-008g**: Each strip and bus MUST have a small "Fx" button. It opens a window that lists, in plain words, the
  effects Voicemeeter has for that strip or bus, following [spec 003](../003-sound-fx-page/spec.md#proposed-kinds).
  It also switches the user's own effects on and off, and its "Add effects" button opens the Sound Fx page; both are
  specified there.
- **FR-008o**: The window MUST let the user choose one of 18 common coloured icons for the strip or bus, or none, which is the default.
  A chosen icon MUST be shown at once, on the left of a strip's heading and on the right of a bus's, MUST move with it, and
  MUST be saved. It changes nothing in Voicemeeter or Windows.
- **FR-008h**: Mute buttons, Fx buttons, sliders and cells MUST visibly change while the mouse is over them.
- **FR-009**: Every control on the page MUST be usable with the keyboard as well as the mouse.

**Staying correct and safe**

- **FR-009a**: Each strip MUST have a button that shows and hides what plays into it, below its heading. All strips MUST be
  closed when the page is opened, also when the user comes back from another page; which ones are open is not saved. A strip MUST slide open and closed within 0.2 seconds,
  together with its cells and the strips below, or change at once if animations are switched off in Windows.
- **FR-009b**: An open strip MUST list its input device or ASIO inputs (Hardware In 1-5) and the applications that play into
  its Windows device, without the user adding them. An application MUST be listed at every device it is connected
  to, as in Voicemeeter's Windows Audio Map: also while it is silent, and where it only records another application, as Discord does for
  its clips (user, 2027-01-01). It is also listed at the device chosen for it in Windows, until it is heard elsewhere. Windows keeps the
  connection from before a move; the application MUST NOT stay listed for that unless it plays there again.
  Windows' own sounds are connected to every device, so they are listed only where they play, or at the default device.
  An application that names its streams after itself ("Reader alerts" of "Reader") MUST stay listed at every device where
  it was heard and at the one chosen for it, whichever stream plays. A stream name used at one device only is shown there.
  Removing an application from a strip to which Windows does not send it MUST change nothing and say that this is changed in the
  application itself.
- **FR-009c**: Each of them MUST have a mute button and a volume slider from 0 to 100%, which are the ones Windows has for the
  application or device. One without a volume in Windows, such as an ASIO input, MUST say so instead.
  So MUST a KS microphone, because KS passes by the volume in Windows. A double-click on an application's slider MUST set
  it to 100%, where Windows starts it. A device has no such volume, and 100% could be far too loud, so its slider MUST NOT.
- **FR-009d**: A button below the list MUST open a window with a search, the applications that have a window or play sound,
  a text box and a "Browse" button for any other application, and for Hardware In 1-5 the input devices and ASIO inputs.
  Voicemeeter's own outputs are not offered, because they can cause feedback.
- **FR-009e**: Adding an application MUST make it play through the strip. An application goes to one strip, so it moves.
  One that has not opened an audio device yet MUST be shown as waiting and be moved once, when it first does.
  Added applications MUST be saved and stay listed while they are closed. Another click MUST remove the application and
  return it to the default device of Windows.
- **FR-009f**: If an application, or a part of it, still plays elsewhere 3 seconds after it was moved, the user MUST be told to change the
  device in that application.
- **FR-009g**: Each application MUST be shown with its own icon, or with a common one if it has none.
- **FR-009h**: An application MUST be movable to another strip by dragging it onto that strip, open or closed, with the same
  result as adding it there. The strip under the mouse MUST be marked. System sounds cannot be moved.
- **FR-009i**: The slider of each application and microphone MUST show how loud it is with a moving bar, as the other sliders
  do. Windows measures this before the volume, so the bar goes from the left end (-60 dB) to the knob (0 dB).
  A muted one shows none. Windows MUST be asked for it only while a strip is open and the window is neither
  minimized nor hidden.
- **FR-009j**: An application that has opened the devices of several strips by its own choice MUST be showable under each of
  them. The window for adding offers this ("Show here too") for a strip whose device it has opened. It MUST NOT move the
  application, MUST be saved, and each strip shows the volume it has there. Since FR-009b lists every connection, this is
  only needed for one from before a move.
- **FR-010**: Changes made outside the application MUST appear on the page within 1 second. A control the
  user is moving at that moment shows them once the user's own change has ended.
- **FR-011**: If a change fails, the application MUST show an error and then show Voicemeeter's actual
  state.
- **FR-012**: The application MUST NOT change anything in Voicemeeter or Windows except as a direct
  result of a user action. Opening or closing the application changes nothing, except for Windows names that
  have to follow Voicemeeter (FR-021), saved formats (FR-008k), the VAIO extensions (FR-012a) and the muting that
  "Push to talk" needs at every start ([spec 006](../006-hotkeys-page/spec.md)).
- **FR-012a**: While the application is open, the VAIO extension of Hardware In 1-5 and A1-A5 MUST be on, because
  routing through their Windows devices needs it (user, 2026-12-29). One that is off when the application opens or
  is switched off later MUST be switched on within 1 second, without extra polling. If Voicemeeter does not accept
  this, for example without the license, the user MUST be told once and it MUST NOT be tried repeatedly.
- **FR-012b**: Only one application MUST control Voicemeeter at a time. A newly started one MUST close the one before
  it and wait for that before connecting. If that takes longer than 5 seconds, it MUST say so and not connect.
- **FR-012c**: A change that Voicemeeter does not carry out in time MUST be repeated once after a new login, before it
  is reported as an error. Voicemeeter ignores changes from this application after another program that controls it
  has disconnected.
- **FR-013**: Any level the application changes MUST stay between -60 dB and +12 dB, and a change of
  more than 6 dB MUST be applied as a fade. Turning a send on, unmuting
  or changing an output device MUST NOT raise any level.
- **FR-014**: When Voicemeeter is not installed, is not running, refuses the connection or is an edition
  that is not supported, the page MUST say which in place of the grid and MUST NOT allow changes.
- **FR-015**: Every change MUST be logged with Voicemeeter's own name for the setting and its old and
  new value.

**Names**

- **FR-016**: The user MUST be able to rename each strip and bus on the page. The new name MUST be
  stored in Voicemeeter, which remains the only place the application reads names from.
- **FR-017**: Renaming a strip or bus MUST also rename the Voicemeeter virtual device in Windows that
  belongs to it, if there is one, unless the user chose to rename in Voicemeeter only (FR-019).
- **FR-018**: The application MUST NOT rename any Windows device that is not a Voicemeeter virtual
  device.
- **FR-019**: Before the first Windows rename, whichever action causes it, the user MUST be told that
  programs which find devices by name may need their device selected again, and MUST be able to rename
  in Voicemeeter only.
- **FR-020**: If the Windows rename fails, the Voicemeeter name MUST be kept and the user MUST be told
  what failed and why.
- **FR-021**: Voicemeeter's names have priority. When the name of a Voicemeeter device in Windows is not the one of
  its strip or bus, the application MUST rename it in Windows, whichever of the two changed and also if that happened
  while the application was closed. It MUST wait until the name has stayed the same for a second. It MUST NOT do this
  before the user has made the choice in FR-019, if the user chose Voicemeeter only, or while Voicemeeter is not
  running. A refused name MUST be reported once and not tried repeatedly.
- **FR-022**: Clearing a name MUST return the strip or bus to its Voicemeeter position name and restore
  the original name of its Windows device. If the user chose to rename in Voicemeeter only, the Windows
  device is left alone.

- **FR-022a**: Two strips or buses MAY have the same name, also if only the case of letters differs. The user MUST be warned
  while entering such a name, before it is applied, and told that their Windows devices will look alike unless the user
  chose Voicemeeter only. While names are equal, also if that was done in Voicemeeter, the headings concerned MUST show a
  sign that says which other ones have the name.

**General words**

- **FR-023**: The user MUST be able to replace the general words the application uses. The defaults MUST
  be "Strip" and "Bus", as in the sketch.
- **FR-024**: Changed words MUST be kept between restarts, MUST be stored in the application's settings
  file, and MUST be restorable to the defaults.

### Out of Scope

- The content of the Audio Flow ([spec 002](../002-audio-flow-page/spec.md)), Sound Fx
  ([spec 003](../003-sound-fx-page/spec.md)), Hotkeys ([spec 006](../006-hotkeys-page/spec.md)), Mic Tray ([spec 007](../007-mic-tray-page/spec.md)) and Audio Map pages.
- Changing Voicemeeter's other strip and bus settings: equaliser, compressor, gate, effects, solo, mono,
  panning. Effects are part of [spec 003](../003-sound-fx-page/spec.md).
- Assigning applications to strips, and Windows per-application volume.
- Presets.
- Hiding or grouping strips and buses.
- Renaming physical audio devices.
- Voicemeeter Banana and Standard.

### Key Entities

- **Strip**: one audio input. Has a position, an optional name, a mute state, an overall level, and a
  send to each bus.
- **Bus**: one audio output. Has a position, an optional name, a mute state and an overall level. A1-A5
  also have an output device.
- **Send**: the cell where a strip and a bus cross. Is on or off, and has its own level.
- **Virtual device**: a Windows playback or recording device created by Voicemeeter that belongs to one
  strip or bus.
- **General word**: a word the application uses for a concept, with a default and an optional
  replacement chosen by the user.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: All names, mutes, levels, output devices and 64 sends match Voicemeeter when compared side
  by side.
- **SC-002**: A user can tell which buses a given strip goes to within 5 seconds of opening the page.
- **SC-003**: A user can turn any send on or off with one click, and hear or see the result in
  Voicemeeter within 1 second.
- **SC-004**: Changes made in Voicemeeter's own window appear on the page within 1 second.
- **SC-005**: Using each control on the page once changes exactly the intended setting each time.
- **SC-006**: Opening and closing the application without touching a control leaves Voicemeeter's
  settings unchanged, except for VAIO extensions that were off, and all Windows device names that already match them.
- **SC-007**: After a general word is changed, no default word it replaced remains visible on the page,
  except where the text refers to Voicemeeter itself.
- **SC-008**: After one rename, the same name is visible on the page, in Voicemeeter and in the Windows
  sound settings within 5 seconds.
- **SC-009**: No physical audio device ever has its Windows name changed by the application.

## Assumptions

- The controls work rather than being read-only, because the request did not ask for a read-only
  page.
- The grid follows Voicemeeter Potato: Strip 1-8 are Hardware In 1-5 then Virtual In 1-3, and Bus 1-8
  are A1-A5 then B1-B3.
- The empty area to the right of Bus 8 in the sketch is spare space.
- Proportions in the sketch are approximate. Colours, sizes and spacing are decided during planning.
- "App title" is a placeholder. The application is called "Voicemeeter Router" until a name is chosen.
- The 1 second limit is a default chosen for this spec, not a figure given by the user.
- "Rename it in Windows" is read as renaming Voicemeeter's own virtual devices, not physical ones. A
  physical device can be used by other programs, and Voicemeeter itself may find it by name.
- Voicemeeter's current driver allows its Windows device names to be changed (Potato manual 3.1.3.4,
  page 122). Older forum posts say names reset at every Windows start; they describe the earlier driver.
  The user tested a changed name on 2026-12-29 with driver 3.5.2.0: it survived a Windows restart.
- Names can still be reset by "Reset Pin Name and Icon" in Voicemeeter's VAIO Control Panel, and
  probably by reinstalling or updating the driver. This is why FR-021 exists.
- Each strip and bus has its own virtual device (Potato manual 3.1.3.4, page 57). "Voicemeeter In 1-5"
  belong to Hardware In 1-5 and "Voicemeeter Out A1-A5" to A1-A5, both only with the VAIO Extension.
  "Voicemeeter Input", "AUX Input" and "VAIO3 Input" belong to Virtual In 1-3, and "Voicemeeter Out
  B1-B3" to B1-B3.
- Planning must also confirm whether Windows needs administrator rights for a rename. If it does, the
  user is asked only when renaming, not when starting the application.
- Text is in English only.
- Voicemeeter Potato is installed on the same computer as the application.

## References

- [VB-Audio: Voicemeeter Potato user manual 3.1.3.4, December 2026](https://vb-audio.com/Voicemeeter/VoicemeeterPotato_UserManual.pdf)
- [VB-Audio forum: Request about messy VAIO names](https://forum.vb-audio.com/viewtopic.php?p=5269) (older driver)
- [VB-Audio forum: Renaming Audio Devices](https://forum.vb-audio.com/viewtopic.php?p=2680) (older driver)
- [Microsoft: Friendly Names for Audio Endpoint Devices](https://learn.microsoft.com/da-dk/windows-hardware/drivers/audio/friendly-names-for-audio-endpoint-devices)
