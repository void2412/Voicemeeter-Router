# Feature Specification: Hotkeys Page

**Feature Branch**: `006-hotkeys-page`

**Created**: 2027-01-01

**Status**: Draft

**Input**: User request of 2027-01-01: "hotkeys page, it is of course for adding hotkey, like how mumble/discord add their hotkey, there will
be a few main part: 1. list of current hotkey (with ability to delete, edit, create hotkey) 2. each hot key line has: Keybind action,
Keybind/keybind combination to active, apply to 3. list of action currently put: toggle mute, push to mute, push to talk, open mixer page
(open the app and show mixer page if app minimized), open audio flow page (open the app and show audio flow page if app minimized)". It is
item 3 in [docs/todo.md](../../docs/todo.md).

*Strip*, *bus* and *cell* are defined in [spec 001](../001-mixer-page/spec.md); *hidden* and the tray icon in
[spec 004](../004-system-tray/spec.md). A *hotkey* is one line of the list: an action, its keys, and what it applies to. Its *keys* are one
key or mouse button, or several held together. It is *held* from the moment all its keys are down until one of them is released.

## Clarifications

### Session 2027-01-01

- Q: What can a hotkey that mutes apply to? → A: Strips, buses and single cells, one or more at once. Not applications.
- Q: When does "Push to talk" begin to keep things muted? → A: At once when the hotkey is made, and at every start of the application. After
  the user unmutes by hand, it stays open until the next press and release.
- Q: Can hotkeys work while a program that runs as administrator is in front? → A: Yes, with a switch on the page. It needs the user's
  permission, because Windows tells such keys only to programs with administrator rights.

## Why

To mute a microphone the user has to find the window and the right button. In a game that is too slow, and the window may be hidden in the
tray. Discord and Mumble solve it with hotkeys, but each only for its own microphone. A hotkey here works on the strip, so for every
program that listens to it.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Mute With a Key (Priority: P1)

The user opens the Hotkeys page, adds a hotkey, chooses "Toggle mute", presses the key they want and chooses the microphone's strip. From
then on that key mutes and unmutes the microphone, whatever program is in front.

**Why this priority**: It is the smallest useful hotkey, and it needs everything the others need: the list, the keys, and the choice of what
it applies to.

**Independent Test**: Add the hotkey, bring another program to the front, press the key twice, and see the strip muted and unmuted in
Voicemeeter.

**Acceptance Scenarios**:

1. **Given** the Hotkeys page is open and empty, **When** the user looks at it, **Then** it says that there are no hotkeys yet and has a
   button to add one.
2. **Given** the user adds a hotkey, **When** they click the field for the keys and press Ctrl+M, **Then** the field shows "Ctrl + M".
3. **Given** a hotkey "Toggle mute" for strip 1, **When** the user presses its keys while another program is in front, or while the window is
   minimised or hidden, **Then** strip 1 is muted, and unmuted at the next press.
4. **Given** the keys stay down, **When** the keyboard repeats them, **Then** the mute changes only once.
5. **Given** the hotkey applies to several strips and only some are muted, **When** it is pressed, **Then** all of them are muted. If all
   are muted, all are unmuted.
6. **Given** a hotkey for the cell of strip 1 in B1 only, **When** the user presses its keys, **Then** strip 1 is no longer heard in B1, and
   still in every other bus.

---

### User Story 2 - Talk or Be Silent While a Key Is Held (Priority: P1)

The user adds "Push to talk" for the microphone: it is on only while the key is held. Or "Push to mute": it is off only while the key is
held.

**Why this priority**: The user named both. They are what most people know from Discord and Mumble.

**Independent Test**: Add "Push to talk" for a strip, hold the key, see the strip unmuted, release it, and see it muted.

**Acceptance Scenarios**:

1. **Given** "Push to talk" for strip 1 and the strip is muted, **When** the user holds the keys, **Then** the strip is unmuted until they
   release one of them, and muted after that.
2. **Given** "Push to mute" for strip 1 and the strip is not muted, **When** the user holds the keys, **Then** the strip is muted until they
   release one of them, and unmuted after that.
3. **Given** "Push to mute" for a strip that was muted already, **When** the user holds and releases the keys, **Then** it stays muted.
4. **Given** "Push to talk" is made for a strip that is not muted, or the application starts with such a hotkey, **When** its keys are not
   held, **Then** the strip is muted at once.
5. **Given** "Push to talk" for a strip, **When** the user unmutes the strip with a click, **Then** it stays open until the keys are pressed
   and released again.
6. **Given** the keys of "Push to talk" are held, **When** the computer is locked, the application ends or the hotkey is deleted, **Then**
   the strip is muted. It never stays open because a release was missed.

---

### User Story 3 - Open a Page With a Key (Priority: P2)

The user presses a key, and the window comes to the front with the Mixer page or the Audio Flow page.

**Why this priority**: The user named both. The tray icon can already open the window, but not a page, and not without the mouse.

**Independent Test**: Add "Open Mixer page", show the Sound Fx page, hide the window, press the key, and see the Mixer page in front.

**Acceptance Scenarios**:

1. **Given** the window is minimised, hidden or behind others, **When** the user presses the keys of "Open Audio Flow page", **Then** the
   window comes to the front with that page.
2. **Given** another page is shown, **When** the user presses the keys, **Then** the page changes, as with a click in the side bar.
3. **Given** there are unsaved changes on the Sound Fx page, **When** the user presses the keys, **Then** the window comes to the front and
   asks about them, as a click in the side bar does.

---

### User Story 4 - Look After the List (Priority: P1)

The user sees all hotkeys in one list and can change or delete each of them.

**Why this priority**: Without it, a hotkey with a wrong key could not be corrected.

**Independent Test**: Add two hotkeys, change the keys of the first, delete the second, restart the application, and see one hotkey that
works with the new keys.

**Acceptance Scenarios**:

1. **Given** there are hotkeys, **When** the page is shown, **Then** each has a line with its action, its keys and what it applies to.
2. **Given** a hotkey in the list, **When** the user edits its action, keys or what it applies to, **Then** the change works at once and is
   there after the next start.
3. **Given** a hotkey in the list, **When** the user deletes it, **Then** its line is gone and its keys do nothing any more.
4. **Given** the user is choosing keys, **When** they press Escape or click elsewhere, **Then** the keys stay as they were.
5. **Given** a hotkey without keys, or without anything it applies to although its action needs that, **When** the page is shown, **Then**
   its line says what is missing, and it does nothing.

---

### User Story 5 - Hotkeys Over Programs That Run as Administrator (Priority: P3)

Some games and tools run as administrator. While one is in front, Windows tells other programs nothing about keys. The user switches "Also
over programs that run as administrator" on, allows it once in the window Windows shows, and hotkeys act there too.

**Why this priority**: The user asked for it. Most programs do not run as administrator, and everything else works without it.

**Independent Test**: Switch it on, allow it, bring a program that runs as administrator to the front, press the keys of "Toggle mute", and see
the strip muted. Sign in to Windows again and repeat it, without being asked.

**Acceptance Scenarios**:

1. **Given** the switch is off, **When** the page is shown, **Then** it says that hotkeys do not act while such a program is in front.
2. **Given** the user switches it on, **When** they allow it in Windows' window, **Then** all hotkeys act over such programs too, also "Push
   to talk" with its release.
3. **Given** the user switches it on, **When** they do not allow it, **Then** the switch goes back to off, and hotkeys work as before.
4. **Given** it was allowed, **When** the application or Windows is started again, **Then** it works without asking again.
5. **Given** the user switches it off and allows that in Windows' window, **When** that is done, **Then** nothing of this application runs or
   can be started with administrator rights any more.

### Edge Cases

- The user presses the keys of an existing hotkey while choosing keys: they are chosen, and no hotkey acts.
- Two hotkeys have the same keys: both act, and both lines say so. This is useful, for example to open one microphone and close another.
- The keys of one hotkey are part of another's, such as M and Ctrl+M: with Ctrl+M only that one acts.
- Other keys are held as well, such as Shift for running in a game: the hotkey still acts.
- Two hotkeys "Push to talk" apply to the same strip: it is muted when neither is held any more.
- "Push to mute" and "Push to talk" apply to the same strip: the last press counts. The release of "Push to mute" does not open it unless "Push to
  talk" is held.
- "Push to mute" is held and its release cannot be noticed: the strip stays muted until the user unmutes it. A guess never opens a
  microphone.
- The strip is muted or unmuted in Voicemeeter or by a click while "Push to talk" is held: the release mutes it all the same.
- Voicemeeter is not running: hotkeys that mute do nothing, and nothing is made up for later. When it comes back, what "Push to talk" applies
  to is muted, as at the start. Hotkeys that open a page work.
- The application ends, or the last "Push to talk" for something is deleted: it stays muted. The user unmutes it with a click.
- A cell is empty (off) and a hotkey applies to it: it counts as muted, so unmuting sends the strip to that bus.
- A strip is muted and "Push to talk" applies only to its cell: the cell opens, but nothing is heard, because the strip is muted.
- "Push to talk" is held while a program that runs as administrator comes to the front, and User Story 5 is switched off: the release cannot be
  noticed, so it is muted within 1 second, also if the keys are still held. If they are still held when another program is in front again, it opens again
  until they are released (decided by the user on 2027-01-02, so that the next press counts after a release that nobody could notice). "Toggle mute" can
  mute in this case, but not unmute; so after such a release, unmuting can need a second press.
- Windows shows its own window for a permission or the sign-in: no hotkey acts there, whatever is switched on.
- The part that runs with administrator rights is missing or does not start: hotkeys work as without it, and the page says so.
- The application was updated and that part is still from the version before: the same, and the page says to switch it off and on again.
- The user has no administrator rights on this computer: the switch cannot be changed, and the page says why.
- The application itself runs as administrator: hotkeys act everywhere already. The page says so and has no switch.
- The application crashes or is ended in the Task Manager while "Push to talk" is held: what is open stays open until the next start.
- The left or right mouse button is pressed while choosing keys: it is not accepted. Outside the field it ends the choosing.
- Keys are held already when choosing begins, or when a hotkey is made: they count only after they were released.
- A key is chosen that is used for writing, such as V: it is accepted, because games use such keys, but the line says that it also acts
  while the user writes.
- MicTray runs and uses the same key: both would act, and a mute would be undone at once. See Assumptions.
- The settings file was edited by hand and has an unknown action, key or strip: the application names the wrong entry, as for every other
  setting.

## Requirements *(mandatory)*

### Functional Requirements

**The page**

- **FR-001**: The side bar MUST have a page "Hotkeys", below "Sound Fx".
- **FR-002**: The page MUST list all hotkeys, one line each, with its action, its keys and what it applies to. An empty list MUST say so.
- **FR-003**: The user MUST be able to add, edit and delete a hotkey. A change MUST be kept and work at once, without a "Save" button.
  If it cannot be kept, the reason MUST be shown and the hotkeys MUST stay as they were.
- **FR-004**: The page MUST be usable with the keyboard alone and with a screen reader, except that choosing keys takes every key but Escape
  and Tab.

**Keys**

- **FR-005**: The user MUST choose keys by pressing them, not by writing their names. Allowed are the keys of the keyboard, F13 to F24, and
  the middle and side buttons of a mouse; alone or up to 4 together. The left and right mouse button, Escape and Tab MUST NOT be
  accepted.
- **FR-006**: While keys are being chosen, hotkeys MUST NOT act. Escape or a click elsewhere MUST leave the keys as they were.
- **FR-007**: Hotkeys MUST act whatever program is in front, and also while the window is minimised or hidden. For programs that run as
  administrator, FR-021 decides.
- **FR-008**: The program in front MUST still get the keys, as with Discord and Mumble.
- **FR-009**: A hotkey MUST act when all its keys are held, also if others are held too. If the keys of several hotkeys are held, one whose
  keys are part of a longer combination of another MUST NOT act. With exactly the same keys, both MUST act.
- **FR-010**: A hotkey MUST act once for each press, however long the keys are held.
- **FR-011**: The application MUST NOT keep, log or show any key pressed, except the ones the user chooses for a hotkey.
- **FR-012**: Lines MUST say if something keeps the hotkey from acting as expected: nothing chosen yet, the same keys as another one, or a key
  that is also used for writing. While the switch of FR-021 is off, the page MUST say that hotkeys do not act while a program that
  runs as administrator is in front.

**Actions**

- **FR-013**: These actions MUST be offered:

  | Action | When pressed | When released | Applies to |
  |---|---|---|---|
  | Toggle mute | Mutes all; unmutes them if all are muted | Nothing | See FR-014 |
  | Push to mute | Mutes | Unmutes those that were not muted before | See FR-014 |
  | Push to talk | Unmutes | Mutes | See FR-014 |
  | Open Mixer page | Brings the window to the front with that page | Nothing | Nothing |
  | Open Audio Flow page | Brings the window to the front with that page | Nothing | Nothing |

- **FR-014**: A hotkey that mutes MUST apply to one or more of these, also mixed: strips, buses and single cells. They MUST be shown
  with the names the user gave them and their positions. Muting a cell MUST leave it visible as muted, as its
  mute button does.
- **FR-015**: "Push to talk" MUST keep what it applies to muted while it is not held: from the moment the hotkey is complete, at every start of
  the application, and when Voicemeeter comes back. If the user unmutes it by other means, it MUST stay so until the next press and release.
  The page MUST say that it is muted from now on.
- **FR-016**: What "Push to talk" has unmuted MUST be muted within 1 second if its release cannot be noticed: when the computer is locked or
  goes to sleep, a program comes to the front over which hotkeys do not act, or the keys are up again for any other reason. The same MUST
  happen before the application ends, and when the hotkey is changed or deleted. In none of these cases MUST anything be unmuted: what "Push to
  mute" has muted stays muted then.
- **FR-017**: A mute by hotkey MUST be the same as by a click: the real one in Voicemeeter, shown on all pages, and in the log.
- **FR-018**: While Voicemeeter is not connected, hotkeys MUST write nothing.

**Keeping them**

- **FR-019**: Hotkeys MUST be kept in the settings file, in a form that can be read and edited by hand.
- **FR-020**: Without a hotkey that can act, the application MUST NOT watch keys at all, except while the user chooses keys.

**Over programs that run as administrator**

- **FR-021**: The page MUST have a switch "Also over programs that run as administrator", off at first. While it is on, FR-007 to FR-010 and
  FR-016 MUST hold for such programs too.
- **FR-022**: Switching it on MUST ask for the user's permission with Windows' own window, once. After that it MUST work without asking until it
  is switched off, also after Windows is started again. If the user does not allow it, or it fails, the switch MUST go back to off and the reason MUST be shown.
- **FR-023**: Only the watching of keys MUST get administrator rights, not the application with its window and its writes to Voicemeeter. That
  part MUST take no orders except which keys to watch, and report nothing except whether these are down.
- **FR-024**: It MUST NOT give other programs a way to administrator rights: what is started with these rights MUST be kept where a program
  without them cannot change it.
- **FR-025**: Switching it off MUST remove everything that was set up for it. Windows asks for permission for that too. If the user does not
  allow it, the switch MUST stay on.

### Not in This Feature

- Muting applications with a hotkey.
- Other actions: volume up and down, effects, moving applications, turning cells on and off for good.
- Sounds and a display on the screen when a hotkey mutes. They come with MicTray (items 2 and 5 of the to-do list).
- Taking over the hotkey from MicTray's own settings.
- Game controllers and MIDI.
- Keeping the keys from the program in front.
- Profiles, or hotkeys for certain programs only.

### Key Entities

- **Hotkey**: one action, up to 4 keys, and for actions that mute, the strips, buses or cells it applies to. It can act when it has at
  least one key and what its action needs. Its place in the list has no meaning.
- **Action**: one of the five in FR-013.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Somebody who knows hotkeys from Discord makes a working "Toggle mute" for their microphone in less than 30 seconds.
- **SC-002**: The mute changes within 0.1 seconds after the press or release, also while the window is hidden.
- **SC-003**: In 100 presses and releases of "Push to talk" in a row, also fast ones, the strip is muted after every release.
- **SC-004**: "Open Mixer page" shows the page within 1 second, also from the tray.
- **SC-005**: After the application was ended and started again, every hotkey works as before.
- **SC-006**: With hotkeys and the hidden window, the application uses at most 0.5% of one processor core more than without.
- **SC-007**: With the switch of FR-021 on, SC-002 and SC-003 hold while a program that runs as administrator is in front, and Windows asks for
  permission only when the switch is changed.

## Assumptions

- "Open the app" in the request means the running application whose window is minimised or hidden. A hotkey cannot start an application that
  is not running; "Start with Windows" (spec 004) is for that.
- If the page is already in front, its hotkey changes nothing. It does not hide the window.
- MicTray has a hotkey of its own (F22 at first). Until it is part of this application, the user chooses another key in one of the two.
- Discord and Mumble have to be run as administrator themselves for such programs. Here only the watching of keys gets these rights, because the
  whole application with them would ask at every start and could not start with Windows in the way it does today.
- The plan found a way for FR-022 to FR-025. It is tried with the user before User Story 5 is built. If it fails, that story is put off; the
  rest does not depend on it.
- While that switch is on, another program of the user could ask the part with administrator rights for keys, too, also for those pressed in
  a program that runs as administrator. It gets no rights by that. Windows offers no way to prevent it; the page says it.
- The user can give administrator rights on this computer. Otherwise Windows does not allow the switch.
- Some games keep all keys to themselves or forbid programs that watch keys. Nothing is done to get around that.
- An older version of the application refuses a settings file with hotkeys, as with every new entry. That is said in the pull request.
