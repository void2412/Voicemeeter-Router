# Implementation Plan: Mic Tray Page

**Branch**: `007-mic-tray-page` | **Date**: 2027-01-02 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `specs/007-mic-tray-page/spec.md`

## Summary

A page "Mic Tray" lists mic trays. Each is linked to strips, buses or cells with the grid of the Hotkeys page, and is edited in a window of its own. The
thread that has the application's tray icon gets one more icon and one menu for each mic tray; a second thread has the overlays. `Shell` compares what Voicemeeter reports
with what was shown in its 20 ms step, tells both, and has the sounds played on a third thread. Menu, overlay and window send the same
list of changes back, so there is one place that changes settings and one that mutes.

Drawing, overlay and placing on the screens are taken over from the user's own MicTray, which has run with them on this computer. The findings are in
[research.md](./research.md).

## Technical Context

**Language/Version**: Rust stable, edition 2024

**Primary Dependencies**: As before (`gpui-kit` =1.2.0, `windows` 0.101, `serde`, `toml`, `log`). New direct ones, both already part of the
application through `gpui-kit`: `tiny-skia` 0.12 (draws icon and overlay, FR-007, FR-013) and `image` 0.25 (reads the user's pictures, FR-022). One more feature of
`windows`: the colour dialog

**Storage**: `settings.toml`; chosen pictures and sounds as files in the folder `mic-trays` beside it ([contract](./contracts/external-interfaces.md))

**Testing**: `cargo test`: rules, file checks, drawing, placing and WAV files without Windows' tray or sound; page and window in headless windows with stand-ins.
Real icons, overlay and sounds: manual check ([quickstart.md](./quickstart.md))

**Target Platform**: Windows 10 and 11, 64-bit, with Voicemeeter Potato

**Project Type**: Desktop application, one executable

**Performance Goals**: A change is shown within 0.2 seconds and heard within 0.3 (SC-002). At most 0.5% of one core more with three mic trays (SC-006)

**Constraints**: Constitution v2.1.0. The overlay never takes the keyboard. Nothing is drawn, opened or asked while nothing changes

**Scale/Scope**: One page, one window, a few mic trays in practice, 80 things to link to

## Constitution Check

*Checked before research and again after design, against constitution v2.1.0.*

| Principle | How the plan meets it | Result |
|---|---|---|
| I. Protect ears and speakers | No level is written. Muting and unmuting go through the existing functions of `Mixer`, as for hotkeys. Tests for each write | Pass |
| II. Voicemeeter is the core | The state shown is the one Voicemeeter reported. No copy is kept; without a connection it is "not known" and nothing is written. Playing a short sound is no mixing or routing: it is an ordinary program sound that Windows routes | Pass |
| III. Thin wrapper over the Remote API | Only `Strip[i].Mute`, `Bus[i].Mute` and the sends, as today | Pass |
| IV. Configuration is a plain file | Readable entries in `settings.toml`; a wrong one is named. Pictures and sounds are files that the entries name | Pass |
| V. Testable without audio hardware | Sounds go through a trait with a stand-in, as the tray does. The rules know no Windows | Pass |
| VI. Simple and observable | One executable. Two direct dependencies that are compiled in already, reasons above. Mutes are logged as every write | Pass |
| User interface: GPUI only | Page and window are GPUI. The overlay is not | **Deviation**, see [Complexity Tracking](#complexity-tracking) |
| Undocumented Windows interfaces | None | Pass |

## Project Structure

### Documentation (this feature)

```text
specs/007-mic-tray-page/
├── spec.md
├── plan.md                      # This file
├── research.md
├── data-model.md                # Mic trays, their state, changes, and when a sound is played
├── quickstart.md
├── contracts/external-interfaces.md
├── checklists/requirements.md
└── tasks.md                     # Made by /speckit-tasks
```

### Source Code (repository root)

```text
src/
├── mics.rs            # New: mic trays as they are saved, their state, the changes, and the rules for sounds. No Windows
├── mic_art.rs         # New: the symbols, the user's pictures, and the picture of an overlay
├── overlay.rs         # New: the overlay's window, and where it may be on the screens
├── sounds.rs          # New: WAV files, the built-in tones, and the thread that plays them
├── mics_page.rs       # New: the page with the list
├── mic_window.rs      # New: the window of one mic tray
├── tray.rs            # Several icons instead of one; the menu of a mic tray
├── app.rs             # `is_muted` and the writing of mutes, shared with the mic trays; page in the side bar, state → tray and sounds, changes → settings and mixer, the window
├── mixer.rs           # Asks what Voicemeeter has reported, without what was only asked for
├── hotkeys_page.rs    # The grid and the names of targets become functions that the window uses too
├── hotkeys.rs         # "Push to mute" forgets what the user has decided with a mic tray
├── settings.rs        # The mic trays in the file, with their checks
├── sources.rs         # The names of the playback devices
└── main.rs            # Names the new files
```

**Structure Decision**: One file for each reason to change. `mics.rs` has everything that can open a microphone or is saved, and no Windows code, so that
it can be tested and reviewed alone.

## Design

### The way of a change

```text
Voicemeeter → Mixer → Shell (every 20 ms) → tray thread: icon, tooltip, menu
                         │      ├→ overlay thread
                         │      └→ sound thread, if the state changed
                         ↑
   icon, menu, overlay, window → Change → Shell → Settings  (then saved, and shown as above)
                                              └→ Mixer     (only Mute)
```

- `Shell` makes the list of what has to be shown from settings, mixer and devices, and sends it only if it differs from the last one.
- A `Change` names the mic tray by its number in the file. A number is not used again before the application starts anew, so nothing from a menu or a dialog that was open can reach a mic tray
  that was added later. A change for a number that is gone does nothing.
- What mutes or unmutes also carries the [stamp](./data-model.md#stamp) it was offered with. After a change of the links or a lost connection it does nothing. Results of dialogs need no stamp: they belong
  to the mic tray, whatever it is linked to.

### Muting

- The state shown comes from `Mixer::reported`, which is new: on, off, or nothing while Voicemeeter is not connected. What the user sees can therefore not be a
  wish (FR-008).
- A click decides with the state that its icon showed, and carries it. What a hotkey or a page has asked for does not count: an icon that says live mutes, also while a mute by a hotkey is on
  its way, and so cannot open the microphone.
- Only the [wish](./data-model.md#a-wish) of a click on the same mic tray turns the next click around, as long as the icon has not shown its result. So the second of two quick clicks undoes the first (FR-011).
  The tray thread reports what it has shown in the same channel as the clicks, so that their order is kept.
- The menu sends "mute" or "unmute", never "the other one" (FR-012).
- Each change from a mic tray takes its targets out of what "Push to mute" opens on release (`State.silenced` in `hotkeys.rs`), as "Toggle mute" does.
- Enter and Space open the menu, because Windows may report them twice. Only a selection directly after the release of the mouse button is a click ([research](./research.md#7-clicks-and-keys-on-the-icon)),
  and all of these are counted.
- A wish waits until `Mixer` has nothing pending for it. If Voicemeeter then reports something else, a notification says so.

### Icons and menus (`tray.rs`)

- The same thread and the same window that is never shown, because these already handle a restarted taskbar, a late one after signing in, and the end of the
  application. Each icon has its number there; the application's own keeps 1, a mic tray has 100 and its number.
- What belongs to one icon is kept for each: what Windows has taken last, whether the icon is there, and whether the log already says that it is missing. Only what Windows has taken counts as shown.
  If it refuses a change, the icon is taken away and added again at once, so that an old picture does not wait for a timer. If that fails too, one timer tries all missing icons every second. An icon
  that is not there takes no clicks. Only if the taskbar does not even take an icon away can an old picture stay until it answers again.
- After each adding, the version of the messages is set and the answer checked; if Windows refuses, the icon counts as not added. Messages are told apart by the number in the upper half of `lParam`.
- `Tray::is_added`, on which the way back to the hidden window depends, is about the application's own icon alone.
- The menu is filled from the last list, with its stamps. Each entry notes its `Change`, so that text and effect are written in one place.
- While a menu is open, Windows still delivers messages to that thread: icons go on.
- If the application's own icon is missing, closing the window ends the application, and a hidden window opens by itself, as today. Icons of mic trays do not count for that, whether they are there
  or not.

### Overlay (`overlay.rs`)

- A layered window for each overlay that is on, made by a thread of its own, which never calls the taskbar: always on top, no taskbar button, never active. It is drawn once for each change and
  then belongs to Windows; nothing runs while nothing changes.
- If Windows refuses a picture, the overlay is hidden and tried again every second.
- Dragging moves it on that thread alone and is saved at the end. Any place that is wholly on screens that touch each other is allowed, as in MicTray.
- Over the taskbar, Windows puts the taskbar on top again and again. Only while an overlay reaches there, a timer looks every 450 ms whether the
  taskbar is above it, and raises it only then.
- Size and place are in pixels of the screen. With only one mic tray it is as wide as in MicTray. With names it grows with the text, up to 280 instead of
  154 units, and a longer name is cut.

### Sounds (`sounds.rs`)

- Windows converts all ordinary WAV formats itself, so a file is only taken apart and checked, not converted.
- For each sound the output is opened anew and the one before of the same mic tray ends. So it always plays where Windows or the user wants it now, and nothing has to be
  watched in between. The last output stays open without playing, so that the application stays visible in Windows' volume mixer.
- There is no sound until a [baseline](./data-model.md#when-a-sound-is-played) is taken. Mic trays that change in the same step share a sound, and no time limit is used.
- The thread is started with the first sound.
- A chosen device that is missing plays nothing; `Shell` knows the list of devices and says it in window and menu.

### Page and window

- The page: a line for each mic tray with its icon, names, state, "Edit" and "Delete". "Add mic tray" saves a new one without links and opens its window, as
  "Add hotkey" adds a line.
- The window: the links with the grid of the Hotkeys page at the top, below them the settings in the order of the menu. It is made like the settings window and
  watches the same settings, so menu and window always agree.
- One window for all, which shows another mic tray when the user clicks another "Edit".
- "Own colour…", "Picture…" and the sound files use Windows' dialogs, from menu and window alike. They run beside the application, which goes on.

### Pictures and sound files

- A chosen file is read and checked in the background. The copy is made with `File::create_new`, which fails if the name is taken; then the next number is tried. A picture is made 64 by 64 pixels,
  as in MicTray.
- Order: write the copy, then save the settings. If that fails, the settings stay as they were. No file there is ever overwritten or deleted, also not the new copy ([why](./research.md#10-chosen-files)).
- All settings are saved by `Settings::change` on the main thread, one after the other, as today. Its temporary file is from now on made
  with `File::create_new` under the first free name (`settings.tmp`, `settings.1.tmp`, …), so that a file of the user's with that name is not lost, and is taken away again if saving fails.
- A name in the settings file must be a plain file name without `:`, so that it cannot lead out of that folder.

### Changes to other specifications

[Spec 004](../004-system-tray/spec.md): FR-001 and FR-002 are about the application's own icon. The side bar in [spec 001](../001-mixer-page/spec.md) gets the page.

## Risks

| Risk | How it is handled |
|---|---|
| Windows reports clicks differently than read, for example a double-click as one | The first manual check counts clicks in the log, before overlay and sounds are built on it |
| A mistake in `tray.rs` takes away the application's own icon, and with it the way back to a hidden window | Calls to Windows go through a small trait, so that tests can refuse single icons. Its tests stay as they are; the manual check of spec 004 (steps 1, 2 and 13) is repeated |
| The sound of a mute wakes an idle output late, such as Bluetooth headphones | Opening takes 9 to 21 ms here; what a device adds is outside the application |
| Each new connection of the application to a device makes it read the list of programs again | The connection stays until the next sound. Measured in the manual check with SC-006 |

## Complexity Tracking

| Violation | Why Needed | Simpler Alternative Rejected Because |
|---|---|---|
| The overlay is a plain Windows window, not GPUI ("the application MUST use GPUI for its windows and interactive controls") | FR-014: a click or drag must never take the keyboard from a game. SC-006: at most 0.5% of one core for three mic trays while nothing changes | Measured ([research](./research.md#2-the-overlays-window)): three empty GPUI pop-ups cost 1.1% to 1.3% of one core at rest, one alone 0.6%, three layered windows at most 0.1%. The user chose the latter on 2027-01-02. GPUI costs that because it asks each visible window to draw again 120 times a second. Catching that from outside saves nothing. The focus alone could have been solved with GPUI. The exception is for this one window: it shows a picture, as the tray icon does, and has no controls; everything that is set is set in GPUI windows or the tray menu. No other GUI toolkit is added |
