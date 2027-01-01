# Feature Specification: Mic Tray Page

**Feature Branch**: `007-mic-tray-page`

**Created**: 2027-01-02

**Status**: Draft

**Input**: Items 2 and 5 of the user's list of 2026-12-30 in [docs/todo.md](../../docs/todo.md): take over MicTray, the user's own small program that
mutes one Voicemeeter strip from the tray, with all its settings except the hotkey; the same menu with a right-click on its icon; and a page
with several mic trays instead of one. On 2027-01-02: "Mictray will be deleted and removed so dont need the one click copy. There should be a page for
configuring mictray: show list of mictray, there is a edit button to open new windows to edit that specific mictray (this new windows have the config
like tray menu)". And: "mic tray page: 1. have add mic tray button 2. each mic tray entry have their own config, with link to strips or cells or buses
(just like hotkey toggle mute) 3. to edit/create, a new windows should be opened containing settings like those in right click system tray. except for
those not use like hotkey."

*Strip*, *bus* and *cell* are defined in [spec 001](../001-mixer-page/spec.md), *hidden* and the application's own tray icon in
[spec 004](../004-system-tray/spec.md), *hotkey* in [spec 006](../006-hotkeys-page/spec.md). A *mic tray* is one entry of the new page: what it is linked to, and
an icon in the tray, an overlay and sounds that show whether that is muted. The *overlay* is a small sign that floats over all windows. A mic tray is
*muted* when everything it is linked to is muted, and *live* when anything of it is not.

## Clarifications

### Session 2026-12-30

- Q: Which sounds are played? → A: Discord's stay the default, with a choice of own files. (Since 2027-01-02: two tones of the application are the default, see Assumptions.)

### Session 2027-01-02

- Q: Are the present MicTray settings taken over? → A: No. The user deletes MicTray and sets up a mic tray in its window.
- Q: How are mic trays set up? → A: The page lists them and has a button "Add mic tray". Adding and editing open a window for that one mic tray, with
  the settings of its tray menu, except the ones that are not used here, such as the hotkey.
- Q: What can a mic tray be linked to? → A: Strips, buses and single cells, one or more, as "Toggle mute" of a hotkey.
- Q: What does a left click on its icon do? → A: It mutes or unmutes at once.
- Q: What does "Exit" in its menu do? → A: It switches only this mic tray off. The application goes on. (After the first version, in which it ended the application.)

## Why

A muted microphone that seems open is annoying, and an open one that seems muted is worse. MicTray shows the state beside the clock, over every
window and with a sound, but only for the first strip, and as a second program with its own settings and its own connection to Voicemeeter. Here it
becomes part of the application, for any strip, bus or cell, and replaces MicTray.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - See and Change the Mute From the Tray (Priority: P1)

The user adds a mic tray and links it to the strip of their microphone. An icon beside the clock shows from then on whether it is muted, and a click on it
mutes and unmutes it.

**Why this priority**: The icon is the core of MicTray. Overlay and sounds show the same state in other ways.

**Independent Test**: Add a mic tray for a strip, mute the strip in Voicemeeter and see the icon change. Click the icon and see the strip unmuted in
Voicemeeter.

**Acceptance Scenarios**:

1. **Given** the page has no mic trays, **When** the user looks at it, **Then** it says so and has a button "Add mic tray".
2. **Given** a mic tray for strip 1, **When** strip 1 is muted or unmuted, by a click, a hotkey, or in Voicemeeter itself, **Then** the icon changes, and
   pointing at it shows the strip's name and the state.
3. **Given** the icon is shown, **When** the user clicks it, or right-clicks it and chooses "Mute" or "Unmute", **Then** everything it is linked to is muted or
   unmuted in Voicemeeter, and the icon changes only when Voicemeeter reports it.
4. **Given** a mic tray for strips 1 and 2 of which only strip 1 is muted, **When** the user looks at the icon, **Then** it says live. **When** they click it,
   **Then** both are muted.
5. **Given** a mic tray for the cell of strip 1 in B1 only, **When** the user clicks the icon, **Then** strip 1 is no longer heard in B1, and still in every other
   bus.
6. **Given** Voicemeeter is not running, **When** the user looks at the icon, **Then** it shows a question mark, and neither a click nor its
   menu changes anything.
7. **Given** two mic trays, **When** what the second is linked to is muted, **Then** only its icon changes.

---

### User Story 2 - Set Up Each Mic Tray in Its Own Window (Priority: P1)

The page lists all mic trays. "Add mic tray" and "Edit" open a window with what the entry is linked to and everything its tray menu offers, for this one
only.

**Why this priority**: The user asked for it. With several mic trays, it has to be clear which one is being changed.

**Independent Test**: Add two mic trays, click "Edit" on the second, link it to another strip and change its overlay size, and see only its icon and overlay
change, and the new size in its tray menu.

**Acceptance Scenarios**:

1. **Given** the page, **When** the user clicks "Add mic tray", **Then** a window for the new one opens and asks what it is linked to.
2. **Given** the window of a new one, **When** the user chooses a strip, **Then** its icon is in the tray, and its line in the list names the strip.
3. **Given** there are mic trays, **When** the page is shown, **Then** each has a line with its icon, what it is linked to, its state, "Edit" and "Delete".
4. **Given** the list, **When** the user clicks "Edit" on a line, **Then** a window opens that names it and has its settings.
5. **Given** the window is open, **When** the user changes a setting, **Then** it works at once, without "Save", and the tray menu shows it too.
6. **Given** the window is open, **When** the user changes the same setting in the tray menu, **Then** the window shows the new value.
7. **Given** two mic trays, **When** the user chooses "Exit" in the menu of one, **Then** its icon and overlay disappear and its line says "Off", the other and the application go on,
   and the switch in its line brings it back as it was.
8. **Given** a mic tray, **When** the user deletes it, **Then** its icon, its overlay and its window disappear, and what it was linked to stays as it is.

---

### User Story 3 - See the State Over Every Window (Priority: P1)

The overlay shows the state while the user plays or works in another program. The user drags it where it does not disturb.

**Why this priority**: The user had it switched on in MicTray.

**Independent Test**: Switch the overlay on, drag it to another screen, change its size, restart the application, and see it in the same place and size,
changing with the mute.

**Acceptance Scenarios**:

1. **Given** the overlay of a mic tray is on, **When** its state changes, **Then** the overlay shows the new state, whatever program is in front, and also while
   the window is hidden.
2. **Given** the overlay is shown, **When** the user drags it, **Then** it moves with the mouse, also to another screen and over the taskbar, but never
   off the screens.
3. **Given** the overlay is shown, **When** the user drags its corner, or chooses a size in the menu or in the window, **Then** it gets between 60% and 300%
   of its normal size.
4. **Given** the overlay is somewhere else, **When** the user chooses "Bring overlay here", **Then** it is on the screen with the mouse, and switched on.
5. **Given** the user clicks or drags the overlay, **When** another program is in front, **Then** that program stays in front and keeps the keyboard.

---

### User Story 4 - Hear the Change (Priority: P2)

The user hears one sound when the microphone is muted and another when it is open again, without looking.

**Why this priority**: The icon and the overlay already show the state. The sounds help while neither can be seen.

**Independent Test**: Switch the sounds on and mute the strip in Voicemeeter: the mute sound is heard once. Start the application again: nothing is heard.

**Acceptance Scenarios**:

1. **Given** sounds are on for a mic tray, **When** its state changes, by whatever means, **Then** the sound for the new state is played once.
2. **Given** sounds are on, **When** the application starts, or Voicemeeter comes back, **Then** no sound is played.
3. **Given** the user chooses "Test sounds", **When** they pick one, **Then** it is heard, and nothing is muted or unmuted.
4. **Given** the user chose a device for the sounds, **When** that device is missing, **Then** nothing is played on any other device, and the window says so.
5. **Given** the user chose sound files of their own, **When** the state changes, **Then** those are played.

---

### User Story 5 - Make the Icons Look Different (Priority: P2)

With several mic trays, the user gives each its own colours or pictures, so that they can tell them apart.

**Why this priority**: It was part of MicTray, and with several icons it is needed more. The ready-made looks work without it.

**Independent Test**: Choose another colour for muted and a picture for live, and see both in the tray, in the list and in the overlay.

**Acceptance Scenarios**:

1. **Given** a mic tray, **When** the user chooses one of the ready-made colours or a colour of their own for muted or live, **Then** the icon and the
   overlay have it at once.
2. **Given** a mic tray, **When** the user chooses a picture, **Then** the icon and the overlay show it instead of the microphone, also after the picture's
   file was moved or deleted.
3. **Given** a file that is not a picture, **When** the user chooses it, **Then** the reason is shown, and the look stays as it was.

### Edge Cases

- A mic tray is linked to nothing, because it was just added or its last link was taken away: it has no icon, overlay or sounds, and its line says what is missing.
- A mic tray is switched off while what it is linked to is muted: that stays muted. Hotkeys, the Mixer page and the button in its window still work for it. A click or a menu from before does
  nothing, and a sound that has begun is played to its end.
- Several mic trays are linked to the same strip: all of them show its state, and each can change it.
- A cell is empty (off): it counts as muted, and unmuting sends the strip to that bus, as with a hotkey.
- A strip is muted and a mic tray is linked only to one of its cells that is on: it says live, although nothing is heard, because the strip itself is muted. The
  window says that this can happen.
- Windows puts new tray icons behind the arrow beside the clock. An application cannot change that; the page says how to drag them out.
- The Windows taskbar restarts: all icons come back by themselves.
- A strip or bus is renamed, or moved to another place on the Mixer page: the mic tray keeps its links and shows the new name.
- The user clicks the icon twice quickly: each click counts, so what was all muted or all live is so again. Of a mixed group, the first click mutes all and the second opens all, also
  what was muted before, as two times "Toggle mute" do. A click before the last one is confirmed is not lost.
- The user clicks while a mute by something else, such as a hotkey, is not confirmed yet: the click does what the icon shows. An icon that still says live mutes, and
  never opens the microphone that is just being muted.
- A menu or a question for a file is open while the links of its mic tray are changed, or while it is deleted: "Mute" and "Unmute" from before then do nothing, and a file goes to no
  other mic tray.
- Windows does not take a new picture for an icon: the application takes the icon away at once and adds it anew, until Windows takes it, so that an old picture does not stay. Only while the
  taskbar itself does not answer can an old picture stay; a click on it does nothing then. The application's own icon does not depend on those of the mic trays.
- The user chooses "Mute" in the menu or the window and then clicks an icon that still says live: it stays muted. Only a click turns the next click around.
- The user holds "Push to mute" and mutes the same strip with the mic tray: it stays muted when the key is released, because the user has decided anew. "Toggle mute" does the same.
- Voicemeeter is closed and started again while a menu is open: its "Mute" and "Unmute" do nothing any more.
- The user clicks the icon and presses "Toggle mute" right after it, before the click is confirmed: these are two changes, one after the other, with the same result as two clicks. It is the hotkey's rule of
  spec 006.
- The user clicks the icon by mistake: the icon, the overlay and the sound show at once that the microphone is open.
- The tray menu is open while the state changes: "Mute" still mutes and "Unmute" still unmutes, whatever the state is by then.
- "Edit" is clicked for a mic tray whose window is open already: that window comes to the front. There is one window at a time; "Edit" on another shows that one.
- The main window is closed or hidden: the mic tray's window closes with it, as the application's other small windows do. Nothing is lost.
- The mute is changed twice in quick succession: the last state is shown, and no sound is left over from the first.
- One action changes several mic trays at once, and they have the same sound and output: it is heard once, not once for each.
- "Push to talk" (spec 006) applies to the same strip: every press and release changes icon and overlay and is heard, as with any other change. The user can
  switch the sounds off. The mute at the start of the application is silent.
- Voicemeeter does not carry out a mute from the icon or its menu: the icon keeps showing the real state, and the user is told, also while the window
  is hidden.
- A screen is switched off or changes its size: an overlay that is not on any screen any more goes to the top right of the main screen. One that is only
  partly off is moved back.
- Two overlays are on the same place: both stay there, and the user can drag them apart. A new one is not put on top of another.
- A game uses the whole screen in the mode that shuts other windows out: the overlay cannot be seen there. The sounds can be heard.
- A file for a sound is damaged, longer than 60 seconds or not a WAV file: it is not accepted when chosen. If a chosen file cannot be used later, the built-in
  sound or look is used and the window says so.
- The output for the sounds is a device of Voicemeeter: they are treated like the sound of any other application, so they can reach the microphone's
  listeners if the user sends that strip there.
- MicTray is still on the computer and is started: both show the state, and with the same key both act. The user deletes it; the application does nothing
  about it.
- The application is started again while one runs: the icons and overlays of the old one disappear, as its own icon does (spec 004).
- The settings file was edited by hand and has an unknown link, colour or size: the application names the wrong entry, as for every other setting.

## Requirements *(mandatory)*

### Functional Requirements

**The page**

- **FR-001**: The side bar MUST have a page "Mic Tray", below "Hotkeys".
- **FR-002**: The page MUST have a button "Add mic tray" and list all mic trays, one line each, with the icon it has now, what it is linked to by name, its state in words or "Off",
  a switch that turns it off and on, "Edit" and "Delete". An empty list MUST say so. Nothing is in the list until the user adds it.
- **FR-003**: Each mic tray MUST be linked to one or more strips, buses and single cells, also mixed, chosen in the same way as what a hotkey applies to (spec 006,
  FR-014). Without a link, it MUST have no icon, overlay or sounds, and its line MUST say what is missing. While it is switched off, it MUST have none of them either,
  and MUST keep all its settings, also after a new start. Switching it MUST NOT mute, unmute or play anything.
- **FR-004**: "Add mic tray" and "Edit" MUST open a window for that one alone. It MUST name it and offer: whether it is used, its links, mute and unmute, overlay on or off, its size,
  "Bring overlay here", "Reset overlay position", the look for live and for muted, sounds on or off, both sound files, their output, and "Test
  sounds". It MUST NOT offer a hotkey.
- **FR-005**: A change MUST work and be kept at once, without a "Save" button. If it cannot be kept, the reason MUST be shown and the setting MUST stay as it
  was. The window and the icon's menu MUST always show the same.
- **FR-006**: The page, the window and the menu MUST be usable with the keyboard alone, and the page and the window with a screen reader.

**Icon in the tray**

- **FR-007**: Each mic tray that is linked and not switched off MUST have one icon in the tray, beside the application's own. It MUST show muted if everything it is linked to is muted, live if anything of it
  is not, or not known. These MUST differ in shape, not only in colour, unless the user chose pictures. Not known, while Voicemeeter is not connected, MUST be a
  question mark.
- **FR-008**: The icon, the overlay and the sounds MUST follow what Voicemeeter reports, whoever changed it, and MUST NOT show a change that was only asked for.
- **FR-009**: Pointing at the icon MUST show the names of what it is linked to and its state in words. If that is too long, the names MUST be cut, never the state.
- **FR-010**: A right-click on the icon MUST open a menu with what MicTray's has today: the name and state, "Mute" or "Unmute" in bold, show overlay, overlay size,
  bring overlay here, reset overlay position, the look for live and for muted, sounds on or off, output of the sounds, test sounds, "Start with Windows", and
  "Exit". In place of MicTray's entries for its hotkey, it MUST have one that opens the Mic Tray page. "Start with Windows" MUST be that of the
  application (spec 004, spec 005). "Exit" MUST switch only this mic tray off.
- **FR-011**: A left click on the icon MUST do the opposite of what the icon shows: mute everything it is linked to, or unmute it if the icon says muted. Each click MUST
  count once, also of a double-click: a click before the last one of the same icon is confirmed does the opposite of that one. A change that something else has asked for MUST NOT turn a
  click around. While the state is not known, a click MUST change nothing. Enter and Space on the icon MUST open its menu, whose first entry is "Mute" or "Unmute".
- **FR-012**: Muting from the icon MUST be the same as by a hotkey or a click on the Mixer page: the real one in Voicemeeter, in the log, and only while Voicemeeter is
  connected. "Mute" in the menu MUST never unmute anything. If Voicemeeter does not carry a change out, the user MUST be told by a Windows notification. What
  the user has muted or unmuted with a mic tray MUST NOT be changed by the release of "Push to mute".

**Overlay**

- **FR-013**: Each mic tray MUST have an overlay that can be switched on and off. It MUST show the icon's look and "Mic muted", "Mic live" or "Unknown". As soon as
  more than one mic tray is linked to something and not switched off, with their overlays on or off, each overlay MUST show the name of the first thing it is linked to instead of "Mic". An overlay MUST NOT go on showing
  an old state because the taskbar does not answer or Windows refuses a new picture.
- **FR-014**: The overlay MUST be above all other windows, also while the application's window is minimised or hidden. It MUST NOT take the keyboard from the
  program in front, and MUST NOT have a button in the taskbar.
- **FR-015**: The user MUST be able to drag it to any place on any screen, and change its size from 60% to 300% by dragging its corner, with the sizes in the
  menu, and in the window. Place and size MUST be kept. It MUST always be wholly on the screens.
- **FR-016**: "Bring overlay here" MUST put it on the screen with the mouse and switch it on. "Reset overlay position" MUST put it at the top right of the main
  screen, below other overlays that are there.

**Sounds**

- **FR-017**: Each mic tray MUST have a switch for its sounds. While it is on, a change between muted and live MUST play the sound for it once. Changes of
  several that Voicemeeter reports together and that have the same sound and output MUST play it once together.
- **FR-018**: There MUST NOT be a sound when the application starts, when Voicemeeter comes back, or when a setting or link changes, also not for the mute that "Push to talk" makes
  then. Every change after that MUST be heard, however soon it comes.
- **FR-019**: Each mic tray MUST have its own two sounds and its own output for them. The user MUST be able to choose a WAV file of up to 60 seconds for each sound, and
  to go back to the built-in one.
- **FR-020**: The output MUST be what Windows' volume mixer says for this application, or a device the user chose. While a chosen device is missing, nothing MUST
  be played, and the window and the menu MUST say so.
- **FR-021**: "Test sounds" MUST play either sound without muting or unmuting anything.

**Look**

- **FR-022**: For muted and for live, each mic tray MUST offer green, yellow, white, cyan, lavender and red, a colour of the user's own, and a picture (PNG, ICO,
  JPEG or BMP). At first live is green and muted is yellow, as in MicTray.
- **FR-023**: Pictures and sound files the user chose MUST go on working when the original file is moved or deleted.

**General**

- **FR-024**: All settings of this page MUST be in the application's settings file, in a form that can be read and edited by hand. Chosen pictures and sounds MUST be
  kept as files beside it.
- **FR-025**: Without a mic tray that is linked to something and not switched off, the application MUST behave as before this feature, and use nothing for it.

### Not in This Feature

- Hotkeys: they are on their own page (spec 006), and neither the window nor the menu of a mic tray has one. MicTray's "Game hotkey support" and its count of presses
  are dropped.
- Mic trays for applications.
- Names of their own for mic trays. They are called after what they are linked to.
- Levels, or a sign that somebody is speaking, in the icon or the overlay.
- Taking over settings from MicTray, ending it or removing it. The user deletes it.
- Muting a microphone for programs that use it directly and not through Voicemeeter.
- Overlays in games that shut other windows out.

### Key Entities

- **Mic tray**: whether it is used, one or more links, the look for muted and for live, an overlay (on or off, place, size), and its sounds (on or off, one for muted, one for live, their
  output).
- **Link**: a strip, a bus or a cell, as what a hotkey applies to.
- **Look**: a colour or a picture.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Beside pictures of MicTray's icon and overlay with the same colours and size, the user finds those of this application alike.
- **SC-002**: Icon and overlay show a change within 0.2 seconds, and its sound begins within 0.3 seconds, also while the window is hidden.
- **SC-003**: In 100 changes, made by hotkey and in Voicemeeter, the last state shown is always the real one, and never more than one sound is played for a
  change.
- **SC-004**: After the application was ended and started again, every mic tray has the same links, look, place and size as before.
- **SC-005**: Muting or unmuting takes one click, without opening a window or a menu.
- **SC-006**: With three mic trays, their overlays and the hidden window, and nothing changing, the application uses at most 0.5% of one processor core more than
  without.
- **SC-007**: A mic tray for a strip is set up in less than 30 seconds.

## Assumptions

- "MicTray" means version 1.2.0 of the user's own program. The user said on 2027-01-02 that they have closed and disabled it, and will delete it.
- The user sets up their mic tray in its window, like any other. Nobody enters it into their settings file for them.
- Discord's sounds belong to Discord, so they are not put into the repository or the application. The user can choose them as own files. The application's
  built-in sounds are two simple tones of its own. So nothing has to be replaced before the application is given to others.
- A new mic tray has the overlay and the sounds switched on, as MicTray had at first.
- A new mic tray is in the list as soon as its window opens, as a new hotkey is. The user who does not want it after all deletes it.
- The icon of the application itself stays. FR-001 of spec 004 ("exactly one icon") then means the application's own icon.
- The sounds come from this application, so it appears in Windows' volume mixer, and on the Mixer and Audio Flow pages like any other application that plays
  sound.
- An older version of the application refuses a settings file with mic trays, as with every new entry. That is said in the pull request.
