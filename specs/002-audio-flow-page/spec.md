# Feature Specification: Audio Flow Page

**Feature Branch**: `002-audio-flow-page`

**Created**: 2026-12-29

**Status**: Clarified 2026-12-29, aligned with the finished Mixer page 2026-12-30

**Input**: User description: "this image is for audio flow page. for each sections, item in the sections
should be able to route to the next section by drag, it will then show a line and some animation showing
audio goes from this section to that item of that sections. For example: if I drag discord app and mic to
Input 1 (strip 1) in the Inputs sections, there will be a line from both discord app and mic to going to
input 1 (to the specific item, not the whole section). same goes for others. This page should goes in sync
with mixer section. (so we will have 3 way to route audio, mixer, audio flow and audio map)", with a
picture: [audio-flow-page-layout.png](./audio-flow-page-layout.png)

Terms are defined in [docs/terminology.md](../../docs/terminology.md). The window, sidebar, names and
general words are defined in [spec 001](../001-mixer-page/spec.md) and apply here unchanged.

## Layout From the Picture

```text
+------------------------------------------------------------------------------+
| (title bar)                                                                  |
+------------+-----------------------------------------------------------------+
| Mixer      | [ Add application or device ]                    [ Add Output ] |
| Audio Flow +--------------+    +----------+    +----------+    +-------------+
| Audio Map  | Hardware Mic |    | Inputs   |    | Outputs  |    | Hardware    |
|            | Applications | -> | (Strips) | -> | (Buses)  | -> | Output      |
|            |              |    |          |    |          |    | Devices     |
+------------+--------------+----+----------+----+----------+----+-------------+
```

- Four sections from left to right, in the order the audio travels, with space between them for lines.
- A bar above the sections with an "Add Output" button on the right.
- "Add application or device" is not in the picture. The user asked for it afterwards, "at the top".
- "Audio Flow Page" above the window is read as a caption, not as something on screen.
- The arrows in the picture join whole sections. The description says that lines join single items.

## Clarifications

### Session 2026-12-29

- Q: What does "Add Output" add? → A: An output device to the last section. The section starts with only
  the devices in use, and the button adds another one to drag to.
- Added by the user: each item has a mute button and one slider for the volume of that item.
- Added by the user: applications are listed as in the Windows volume mixer, not all applications. A
  second button at the top, "Add Application", adds one that the Windows volume mixer does not show.

### Session 2026-12-30: what was decided on the Mixer page after this was written

- Strips and buses can be put in an order of the user's own. This page uses the same order (FR-004).
- Applications can already be put on a strip there, by a window and by dragging. The same applications, waiting
  routes and "Show here too" choices apply on both pages; there is one list, not two.
- An application has a line to each strip it is connected to, also while it is silent or only records another
  application there, as Discord does for its clips (spec 001, FR-009b; changed by the user on 2027-01-01).
- The VAIO extension of Hardware In 1-5 is always kept on while the application is open (spec 001, FR-012a).
- Sliders look and behave as on the Mixer page, with the moving bar that shows the sound, and items have the same
  icons. The bar was out of scope here before. Confirmed by the user on the same day.
- The strips on the Mixer page are all closed again when the user comes back to it.

### Session 2026-12-30: added by the user

- Strips and buses show and do the same as their headings on the Mixer page: name, position, bit depth and sample rate,
  and the Fx button. A click on the name opens the same window for renaming, and the Fx button the same window for
  sound effects.
- A click on the output device of A1-A5 opens the same window for choosing it.
- "Add application or device" replaces "Add Application". It opens the same window as on the Mixer page, but what is chosen
  is only put on the page. The user then drags it to a strip.
- Every item has a volume slider with a moving bar.

What follows from this:

- Input devices are added like output devices, so the first section starts with only those in use. Before, it listed
  every microphone, and adding one would have had no effect.
- A click on a name is taken, so each item has a small connector on its right edge for making routes without dragging.

Example of a strip and a bus:

```text
+--------------------------------------+   +--------------------------------------+
| (icon) Main PC                  [Fx] |   | PC Sound test            [Fx] (icon) |
|        Strip 6 · Virtual In 1        o---o Bus 1 · A1                           o---
|        24 bit, 192000 Hz             |   | 24 bit, 48000 Hz                     |
| (mute) ========|====O---  83%        |   | (mute) ========|====O---  83%        |
+--------------------------------------+   | Speakers (Example)                   |
                                           +--------------------------------------+
```

## User Scenarios & Testing *(mandatory)*

### User Story 1 - See where all audio goes (Priority: P1)

As a Voicemeeter Potato user, I open Audio Flow and follow lines from each application and microphone,
through the strips and buses, to the device I hear it on, so I can see my whole setup in one picture.

**Why this priority**: The lines are the page. Dragging only makes sense once the existing routes are
shown correctly.

**Independent Test**: Set up routes in Voicemeeter and Windows, open the page without touching it, and
confirm that there is a line for every route and none that does not exist.

**Acceptance Scenarios**:

1. **Given** Voicemeeter Potato is running, **When** the user opens Audio Flow, **Then** the four sections
   are shown in the order in the picture, with 8 strips and 8 buses.
2. **Given** Discord plays into strip 1's virtual device and a microphone feeds strip 1, **When** the page
   is shown, **Then** one line runs from Discord to strip 1 and another from the microphone to strip 1.
3. **Given** strip 1 is sent to A1 and B1, **When** the page is shown, **Then** strip 1 has exactly two
   lines to buses, one to A1 and one to B1.
4. **Given** A1 plays on a device, **When** the page is shown, **Then** a line runs from A1 to that device.
5. **Given** the page is open, **When** a send is changed in Voicemeeter's own window, **Then** its line
   appears or disappears within 1 second.
6. **Given** many lines are shown, **When** the user points at or selects an item, **Then** everything that feeds
   it and everything it feeds, over all sections, stands out from the rest.

---

### User Story 2 - Send applications and microphones to a strip (Priority: P2)

As a user, I drag an application or a microphone onto a strip, so that it plays through that strip
without opening Windows sound settings or Voicemeeter's device menus.

**Why this priority**: It is the example the user gave. The Mixer page can do it too, but one strip at a time.

**Independent Test**: Drag one playing application and one microphone to the same hardware strip, then
confirm in Windows and Voicemeeter that both arrive there.

**Acceptance Scenarios**:

1. **Given** Discord is listed, **When** the user drags it to strip 1, **Then** Discord plays through strip
   1 and a line joins the two items.
2. **Given** Discord already goes to strip 1, **When** the user drags a microphone to strip 1, **Then** both
   lines are shown and Discord's route is unchanged.
3. **Given** Discord goes to strip 1, **When** the user drags it to strip 7, **Then** it moves: the line to
   strip 1 is replaced by a line to strip 7.
4. **Given** strip 1 already uses a microphone, **When** the user holds another microphone over strip 1,
   **Then** the page says which microphone would be replaced before the user lets go.
5. **Given** a microphone, **When** the user holds it over Virtual In 1-3, **Then** the strip is shown as
   not possible with the reason, and letting go changes nothing.
6. **Given** an application that chooses its own output device, **When** the user drags it to a strip and
   it does not move, **Then** no line is shown to that strip and the user is told to change the
   output device inside that application.

---

### User Story 3 - Send strips to buses and buses to devices (Priority: P3)

As a user, I drag a strip onto a bus, and a bus onto an output device, so I can build the rest of the path
the same way.

**Why this priority**: The Mixer page already offers these routes. Here they complete the picture.

**Independent Test**: Drag one strip to a bus and that bus to a device on the page, then confirm both on the Mixer
page and in Voicemeeter.

**Acceptance Scenarios**:

1. **Given** strip 2 is not sent to A2, **When** the user drags strip 2 to A2, **Then** the send turns on, a
   line appears, and the same cell on the Mixer page is on.
2. **Given** strip 2 is already sent to A1, **When** the user drags it to A2, **Then** both lines are shown.
3. **Given** A2 plays on headphones, **When** the user drags A2 to speakers, **Then** A2 plays on the
   speakers instead, and the Mixer page shows the same device.
4. **Given** B1, **When** the user tries to drag it to an output device, **Then** nothing changes and the
   page explains that B1-B3 are picked up by other programs instead.

---

### User Story 4 - Set the volume of any item (Priority: P4)

As a user, I mute any item or move its slider, in any of the four sections, so I can fix something too loud
or too quiet at the point where I see it.

**Why this priority**: The user asked for it on every item. Routing comes first, because strips and buses
can already be controlled on the Mixer page.

**Independent Test**: Use the mute button and slider on one item in each section and confirm the same change
in the Windows volume mixer or Voicemeeter, and nowhere else.

**Acceptance Scenarios**:

1. **Given** Discord and a browser play through strip 1, **When** the user lowers Discord's slider, **Then**
   only Discord gets quieter, and the Windows volume mixer shows the same volume.
2. **Given** strip 1 has two applications, **When** the user mutes strip 1, **Then** both are silent, their own
   mute buttons do not change, and the Mixer page shows strip 1 as muted.
3. **Given** the page is open, **When** an item's volume is changed in Windows or Voicemeeter, **Then** its
   slider follows within 1 second.
4. **Given** a muted item, **When** the user unmutes it, **Then** it returns to the volume it had before.
5. **Given** a microphone or output device whose volume Windows does not control, **When** the page is shown,
   **Then** its mute button and slider are unavailable and the page says where to change it instead.

---

### User Story 5 - Remove a route (Priority: P5)

As a user, I select a line and remove it, so I can undo a route where I see it.

**Why this priority**: Moving and replacing already cover part of this, and sends can be removed on
the Mixer page.

**Independent Test**: Remove one line of each kind and confirm that only that route is gone.

**Acceptance Scenarios**:

1. **Given** a line from strip 1 to A1, **When** the user removes it, **Then** only that send turns off.
2. **Given** a line from Discord to strip 1, **When** the user removes it, **Then** Discord goes back to the
   Windows default output device, and a line is shown if that device belongs to a strip.
3. **Given** a line from a microphone to strip 1, **When** the user removes it, **Then** strip 1 no longer
   uses that microphone, and applications on strip 1 keep playing.
4. **Given** a line from A2 to a device, **When** the user removes it, **Then** A2 has no output device.

---

### User Story 6 - See audio moving (Priority: P6)

As a user, I see movement along the lines that carry sound, so I can tell where audio is flowing and where
it stops.

**Why this priority**: The lines are useful when still. Movement makes them easier to read.

**Independent Test**: Play sound in one application, follow the movement to the output device, then mute
its strip and confirm where the movement stops.

**Acceptance Scenarios**:

1. **Given** an application is playing, **When** the user looks at its path, **Then** every line on that path
   moves from left to right as far as the output device.
2. **Given** an application is routed but silent, **When** the page is shown, **Then** its line is visible
   but still.
3. **Given** audio is moving through a strip, **When** the strip is muted, **Then** the lines after the strip
   stop moving if nothing else feeds them, and the lines before it keep moving.
4. **Given** animation effects are turned off in Windows, **When** the page is shown, **Then** nothing moves
   and lines that carry sound are marked in another way.

---

### User Story 7 - Add an output device (Priority: P7)

As a user, I use "Add Output" to put another output device in the last section, so I can drag a bus to it
without the page listing every device on my computer.

**Why this priority**: The devices already in use are shown without it. Until it exists, a new device can
be chosen on the Mixer page and then appears here.

**Independent Test**: Add a device that no bus uses, drag a bus to it, and confirm that the bus plays there.

**Acceptance Scenarios**:

1. **Given** only the devices in use are shown, **When** the user presses "Add Output", **Then** the user can
   choose from the available output devices that are not on the page yet.
2. **Given** the user chooses a device, **When** the choice is made, **Then** the device appears in the last
   section without a line, and no route changes.
3. **Given** an added device that no bus uses, **When** the application is restarted, **Then** the device is
   still on the page.
4. **Given** an added device that no bus uses, **When** the user takes it off the page, **Then** it
   disappears and no route changes.
4a. **Given** an output device that one or more buses use, **When** the user points at its ×, **Then** the page names the
   buses that lose it. **When** the user clicks it, **Then** those buses have no output device and it disappears.
5. **Given** every available device is on the page, **When** the user presses "Add Output", **Then** the page
   says that there is nothing left to add.

### User Story 8 - Add an application or device (Priority: P8)

As a user, I use "Add application or device" to put an application or a microphone on the page that is not there yet, so
I can then drag it to the strip I want.

**Why this priority**: Applications that play sound and microphones in use are listed without it.

**Independent Test**: Add an application that has no audio open and a microphone that no strip uses. Confirm that no route
changed, drag each to a strip, and confirm that both arrive there.

**Acceptance Scenarios**:

1. **Given** an application is not in the Windows volume mixer, **When** the page is shown, **Then** it is not
   listed.
2. **Given** the user presses "Add application or device", **When** the user picks a running application or chooses a
   program file, **Then** it appears in the first section, marked as not playing, without a line.
3. **Given** an added application without audio, **When** the user drags it to strip 7, **Then** the line is
   shown as waiting, and once the application opens audio it plays through strip 7.
4. **Given** an added application, **When** Voicemeeter Router is restarted, **Then** the application is still
   on the page, with its waiting line if it has one.
5. **Given** an added application, **When** the user takes it off the page, **Then** any waiting line is
   dropped. If it has audio open, it stays listed for as long as the Windows volume mixer shows it.
6. **Given** a microphone that no strip uses, **When** the user picks it in the same window, **Then** it appears in the
   first section without a line, no strip's input device changes, and it is still there after a restart.
7. **Given** the window was opened from this page, **When** it is shown, **Then** it has the same search, lists, text box and
   "Browse" as on the Mixer page, names no strip, and marks what is already on the page.

### User Story 9 - Work on a strip or bus without leaving the page (Priority: P9)

As a user, I rename a strip, look at its effects or choose a bus's output device on this page, in the same way as on the
Mixer page, so I do not have to switch pages or learn it twice.

**Why this priority**: The Mixer page already offers all of it.

**Independent Test**: On this page, rename a strip, open the effects of a bus and choose an output device for A2. Confirm that
the windows are the same as on the Mixer page and that both pages show the result.

**Acceptance Scenarios**:

1. **Given** the page is shown, **When** the user looks at a strip or bus, **Then** it shows the same name, position, bit
   depth, sample rate and icon as on the Mixer page.
2. **Given** a strip or bus, **When** the user clicks its name, **Then** the window for its name, icon, format and buffer opens, as
   on the Mixer page. A new name appears on both pages.
3. **Given** a strip or bus, **When** the user presses its Fx button, **Then** the window with its sound effects opens.
4. **Given** A1-A5, **When** the user clicks its output device, **Then** the window for choosing it opens. After a choice, the bus's
   line goes to that device, which is on the page even if it was not before.
5. **Given** B1-B3, **When** the page is shown, **Then** they have no output device to click.
6. **Given** a window was opened on one page, **When** the user opens the same one from the other page, **Then** the open window comes to
   the front instead of a second one.
7. **Given** the user drags a strip by its name, **When** the drag ends, **Then** no window opens.

### Edge Cases

- Voicemeeter is not running, or closes during a drag: the drag is cancelled, the page shows the same
  disconnected message as the Mixer page, and nothing can be changed.
- An item is dropped on empty space, on its own section, or on a section that is not the next one:
  nothing changes.
- A route is dropped that already exists: nothing changes.
- An application closes: its item and line disappear, unless the user added it. One that the user dragged to a strip
  counts as added, as on the Mixer page (spec 001, FR-009e and FR-009h). An added application stays,
  marked as not playing. A device is unplugged: if Voicemeeter still has it
  selected, it stays on the page marked as unavailable.
- An application opens or closes, or a device is plugged in, while the user is dragging: items do not jump
  to a new place until the drag ends.
- An application has several windows or processes: it is shown once, and its slider and mute act on all of
  them. If it plays on several devices at
  once, each has its own line.
- Windows' own system sounds are listed, as in the Windows volume mixer. If Windows does not let them be
  moved, dragging them is not possible and the page says why.
- An added program file is moved or uninstalled: the item is marked as missing and can be taken off the page.
- An application plays on a device that does not belong to a strip: it is listed without a line.
- Hardware strips have no virtual device because the VAIO Extension is missing: applications cannot
  be dropped on Hardware In 1-5, and the page says why.
- A hardware strip's virtual input is switched off in Voicemeeter while an application plays into it: the
  application switches it on again (spec 001, FR-012a).
- An application plays on several strips by its own choice: it has a line to each strip it is connected to or that
  the user chose with "Show here too". Its one slider and mute act on all of them.
- A strip gets a microphone through the ASIO device used by A1: it is shown like any other microphone.
- The user moves A1 away from an ASIO device that also supplies microphones, or removes its line: the page warns,
  before the change, which strips would lose their microphone.
- The user added an ASIO input and A1 no longer uses ASIO: the input stays on the page marked as unavailable.
- One of Voicemeeter's own outputs is selected as a strip's input: the item is shown because it is in use,
  but Voicemeeter's outputs are otherwise not offered, because they can cause feedback.
- A bus stops using a device that the user did not add: the device leaves the page. An added device stays.
- An added device is unplugged: it stays on the page marked as unavailable and cannot be dropped on.
- An added microphone is unplugged: it stays on the page marked as unavailable and cannot be dragged.
- A strip stops using a microphone that the user did not add: the microphone leaves the page. An added one stays.
- More items than fit: each section scrolls. A line to an item outside the visible area leads to the
  edge of the section where that item is.

## Requirements *(mandatory)*

### Functional Requirements

**Sections and items**

- **FR-001**: The Audio Flow page MUST be opened from the sidebar and show four sections, arranged as in
  the picture: Hardware Mic and Applications, Inputs (Strips), Outputs (Buses), Hardware Output Devices.
- **FR-002**: The first section MUST list the microphones, other recording devices and ASIO inputs that a strip uses, the
  applications that the Windows volume mixer shows, and the applications and devices the user has added. It MUST NOT
  list any other. Devices and applications MUST be recognisable as such.
- **FR-003**: Voicemeeter's own outputs MUST NOT be listed as a microphone unless a strip already uses one.
- **FR-004**: The middle sections MUST show all 8 strips and all 8 buses in the order of the Mixer page, with the
  same names, icons, positions and general words. The words "Strips" and "Buses" in the
  headings MUST follow the user's chosen general words.
- **FR-004a**: Each strip and bus MUST show the bit depth and sample rate of its Voicemeeter device and have an Fx button, as on
  the Mixer page (spec 001, FR-008d and FR-008g).
- **FR-004b**: A click on the name of a strip or bus MUST open the window for its name, icon, format and buffer, and the Fx
  button MUST open the one for its sound effects. They MUST be the same windows as on the Mixer page (spec 001, FR-008b,
  FR-008g and FR-008k to FR-008o), and each MUST be open only once for both pages.
- **FR-004c**: A1-A5 MUST show their output device. A click on it MUST open the window for choosing it that the Mixer page
  has. Its result MUST be the same as dropping the bus on that device (FR-016). B1-B3 have none.
- **FR-005**: The last section MUST show every output device that a bus uses and every device the user has
  added, and no others. Every one MUST be removable from the page. For a device in use this MUST also clear it
  from every bus that uses it, and the page MUST name those buses, and strips that lose their ASIO inputs, beforehand
  (asked for by the user on 2026-12-30).
- **FR-006**: The page MUST have an "Add Output" button, placed as in the picture, that lets the user choose
  an available output device to add to the last section. Added devices MUST be kept between restarts in
  the application's settings file. Adding a device, or removing one that no bus uses, MUST NOT change any route. In the
  window of this button a device in use MUST be shown as such and cannot be switched off.

**Lines**

- **FR-007**: The page MUST show one line for each existing route, from one item to one item. It MUST NOT
  show a line for a route that does not exist, except a waiting line (FR-033), which MUST look different.
- **FR-008**: A line from an application MUST show where the application really plays, not only where it was
  told to play, by the same rules as on the Mixer page (spec 001, FR-009b and FR-009j).
- **FR-009**: Pointing at or selecting an item MUST make its whole path stand out: everything that feeds it and everything
  it feeds, over all sections.
- **FR-010**: A line MUST show movement from left to right while its route carries sound, and MUST be still
  when it does not. A muted item passes no sound on. If Windows animation effects are off,
  the line MUST mark sound without movement.

**Routing by drag**

- **FR-011**: The user MUST be able to create a route by dragging an item onto an item in the next section.
  While dragging, the page MUST show which items accept it.
- **FR-012**: Dropping an application on a strip MUST make it play through that strip. An application has
  one route at a time, so dropping it on another strip MUST move it. Only what it plays on a device of its own choice
  stays.
- **FR-013**: The virtual input of a hardware strip MUST be on when an application is dropped on it (spec 001,
  FR-012a). No other setting of the strip MAY change.
- **FR-014**: Dropping a microphone on Hardware In 1-5 MUST select it for that strip and replace the
  strip's previous microphone. It MUST NOT remove applications from the strip. Virtual In 1-3 MUST NOT
  accept microphones.
- **FR-015**: Dropping a strip on a bus MUST turn on that send and leave every other send unchanged.
- **FR-016**: Dropping a bus on an output device MUST make A1-A5 play on that device and replace its
  previous one. B1-B3 MUST NOT accept an output device. An ASIO device MUST be accepted for A1 only.
- **FR-017**: When a drop would replace something, the page MUST name what will be replaced before the
  user lets go. When a drop is not possible, the page MUST say why. The list for connecting without dragging (FR-019) MUST
  say the same before the user chooses.
- **FR-018**: The user MUST be able to remove any line. Removing an application's line MUST return it to the
  Windows default output device; removing a "Show here too" line MUST only hide it; removing any other line MUST
  clear only that route. The one exception is a line of an application that plays there by its own choice: the page MUST
  say that this is changed in that application. If removing the line of A1 takes a microphone from a strip, the page MUST name
  that strip before the line is removed.
- **FR-019**: Every route that can be made or removed with the mouse MUST also be possible with the
  keyboard, without dragging: each item MUST have a connector that opens a list of the next section, in which connections
  can be switched on and off. All other controls MUST work with the keyboard too.

**Staying correct and safe**

- **FR-020**: The Mixer and Audio Flow pages MUST always show the same sends, output devices, levels,
  mutes and names. A change on either page, in Voicemeeter or in Windows MUST appear on the page within
  1 second.
- **FR-021**: If a change fails or has no effect, the page MUST show an error and the route,
  volume or mute that is really set.
- **FR-022**: Creating or removing a route MUST NOT change any volume, level or mute.
- **FR-023**: The application MUST NOT change any route, volume or mute except as a direct result of
  a user action. Opening the page changes nothing. Applying a waiting route counts as the result of the user's drag.
- **FR-024**: When Voicemeeter is not running or the edition is not supported, the page MUST say so and
  MUST NOT allow changes.
- **FR-025**: Every change MUST be logged with its old and new value. Voicemeeter settings MUST be logged
  with Voicemeeter's own names.

**Volume and mute**

- **FR-026**: Every item in all four sections (application, input device, strip, bus, output device) MUST have one mute
  button, one volume slider that shows its value, and a moving bar in the slider that shows how loud it is. The muted
  state MUST NOT be shown by colour alone.
- **FR-026a**: The sliders and bars MUST look, move and be used as on the Mixer page, including double-click: a strip or
  bus goes to 0 dB, an application to 100%, and a device is not reset (spec 001, FR-009c). A muted item shows no bar. Where the sound of a single item cannot be measured, as for one ASIO input, there MUST be no bar rather
  than a wrong one.
- **FR-027**: An application's slider and mute MUST be the ones in the Windows volume mixer. A microphone's and
  an output device's MUST be that device's own volume and mute in Windows. All three range from 0 to 100%.
- **FR-028**: A strip's and a bus's slider and mute MUST be the overall level and mute on the Mixer page, with
  the same limits and fades (spec 001, FR-013).
- **FR-029**: Using a mute button or slider MUST change only that item, and no route. Unmuting MUST NOT raise
  the volume above what it was before muting.
- **FR-030**: If an item has no volume that can be controlled, its mute button and slider MUST be shown as
  unavailable, with the reason and the place to change it. They MUST NOT look as if they work.

**Added applications and input devices**

- **FR-031**: The page MUST have an "Add application or device" button in the bar above the sections. It MUST open the window
  for adding that the Mixer page has (spec 001, FR-009d), with applications, input devices and ASIO inputs.
- **FR-031a**: A choice in that window, opened from this page, MUST only put the item on the page. It MUST NOT route it to a strip
  or change any route. The window MUST name no strip and MUST mark what is on the page. "Show here too" belongs to a strip
  and MUST NOT be offered there.
- **FR-032**: Added applications and devices MUST be kept between restarts in the application's settings file, and MUST be
  removable from the page. For an input device or ASIO input in use this MUST also clear it from every strip that uses it,
  and the page MUST name those strips beforehand (asked for by the user on 2026-12-30). In the window a device in use MUST
  be shown as such and cannot be switched off. An application MUST be removable at any time, which changes no existing
  route; one with audio open stays listed for as long as the Windows volume mixer shows it.
- **FR-033**: The user MUST be able to route an added application that has no audio open. The line MUST be shown
  as waiting, not as an existing route. The route MUST be applied once, when the application next opens
  audio while Voicemeeter Router is running.
- **FR-034**: The mute button and slider of an application without audio open MUST be unavailable until it opens
  audio.

### Out of Scope

- The content of the Audio Map page. It becomes the third way to route audio, in its own specification, after
  a usable version is running (spec 001, TODO(AUDIO_MAP)).
- A strip's separate level in each bus, which is on the Mixer page.
- A2-A5 playing through extra channels of A1's ASIO device (Voicemeeter's ASIO patch for outputs). Such a bus has no
  line to a device.
- Choosing which microphone an application listens to, and showing which programs listen to B1-B3.
- Forcing an application back to its strip each time it starts, if Windows or the application moved it.
- Moving items by hand, hiding strips or buses, and saving presets of routes.
- Network audio, the recorder and external effects.
- Voicemeeter Banana and Standard.

### Key Entities

- **Source**: a microphone, another recording device, an ASIO input, or an application. An
  application goes to one strip; a microphone can feed several hardware strips.
- **Strip** and **Bus**: as in spec 001. A hardware strip takes one microphone plus any number of
  applications; a virtual strip takes applications only.
- **Output device**: a device that A1-A5 can play on. A bus has at most one. Is on the page because a bus uses
  it or because the user added it.
- **Volume**: what an item's slider sets. For applications and devices it belongs to Windows, for strips and
  buses to Voicemeeter.
- **Added application or device**: an application or input device the user put on the page. An application may have a waiting
  route.
- **Route**: a connection from one item to one item in the next section. Exists or not, and carries sound
  or not.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Every line on the page, except a waiting line, matches a route in Voicemeeter or Windows, and every such route has a
  line, when compared side by side.
- **SC-002**: A user can name the device on which a given application is heard within 10 seconds of opening
  the page.
- **SC-003**: A user can send a playing application to a strip with one drag, and hear it there within 2
  seconds, for applications that follow the Windows setting.
- **SC-004**: A user can build a complete path from an application to a device on the page with three drags,
  without opening Voicemeeter or Windows settings.
- **SC-005**: A change on either page or in Voicemeeter is visible on the other page within 1 second.
- **SC-006**: Each drag or removal changes exactly the intended route, and no level or mute, every time.
- **SC-007**: Movement on a line starts and stops within half a second of the sound.
- **SC-008**: With 20 sources and all 64 sends on, dragging and movement never stop for more than 0.05 seconds, and
  audio playback is not disturbed.
- **SC-009**: Opening and closing the page without touching an item leaves all routes, volumes and mutes
  unchanged.
- **SC-010**: Every slider and mute button matches the Windows volume mixer, the Windows device volume or
  Voicemeeter when compared side by side.
- **SC-011**: The applications listed are exactly those in the Windows volume mixer plus those the user added.
- **SC-012**: A user can mute any item that can be muted with one click, and hear the result within half a
  second.
- **SC-013**: Each window opened from a strip or bus on this page shows the same content as from the Mixer page, and a change made
  in it is visible on both pages within 1 second.
- **SC-014**: Adding any application or device changes no route, volume or mute, every time.

## Assumptions

- Movement shows real sound rather than running all the time, because the user asked for it to show that
  audio goes from one item to the other. Sound quieter than -60 dB counts as silence.
- All strips and buses are shown, used or not, so that every one of them can be a target.
- "Add Output" does not add a bus. Voicemeeter Potato always has 8, and all are shown.
- Items can only be dragged to the next section on the right, as described.
- Windows gives each application one output device at a time, so an application moves instead of being
  copied. To hear it in several places, its strip is sent to several buses.
- A hardware strip has one selected input device. An ASIO input is used only when no device is selected
  (Potato manual 3.1.3.4, pages 16 and 44), so one replaces the other.
- An application reaches Hardware In 1-5 through that strip's virtual device, which needs the VAIO
  Extension and has its own switch on each strip (Potato manual, page 57, and its list of settings).
- A microphone and an application can be heard together on one hardware strip, as in the user's example.
  The user tested this in Voicemeeter Potato on 2026-12-30.
- A microphone's or output device's volume and mute in Windows affect every program that uses the device, not
  only Voicemeeter.
- Audio that goes through an ASIO device does not follow the Windows volume. Such microphones and output
  devices have no working slider here; the strip or bus slider next to them does the job. This is how ASIO works; it is
  confirmed with a real device in the manual check.
- Clicking a name opens its window with either mouse button. On the Mixer page it is the right one; the user asked for a
  click here.
- What the Mixer page has below an opened strip is not repeated on the strips here, because the first section shows it.
- "Add application or device" sits at the left of the bar, above the section it adds to, as "Add Output" does.
- A waiting route is applied only once, because Windows then remembers it for that application.
- Some applications, Discord among them, have their own output device setting that can override Windows. The
  page can only show this and tell the user.
- Moving applications may need an undocumented part of Windows. The constitution requires the plan to
  isolate and justify it.
- Voicemeeter does not report how many inputs an ASIO device has. As on the Mixer page, inputs 1 and 2 are offered, and
  higher ones are shown while a strip uses them. Added inputs belong to whichever ASIO device A1 uses.
- Dropping an ASIO input on a strip gives it to both sides, left and right. Separate sides are set on the Mixer page.
- The page is called "Audio Flow", as in the picture. "AudioFlow" in the earlier sketch means the same page.
- The title bar follows spec 001, although this picture leaves it empty.
- The Mixer page is built first, because it provides the window, names and sends that this page uses.

## References

- [VB-Audio: Voicemeeter Potato user manual 3.1.3.4, December 2026](https://vb-audio.com/Voicemeeter/VoicemeeterPotato_UserManual.pdf)
- [Voicemeeter: Updates February 2024](https://voicemeeter.com/voicemeeter-updates-february-2024/) (application and
  hardware signals mixed on Banana's hardware inputs)
- [VB-Audio: VAIOs Extension Potato](https://shop.vb-audio.com/en/misc/39-vaios-potato-extension.html)
