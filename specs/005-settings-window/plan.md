# Implementation Plan: Settings Window

**Branch**: `005-settings-window` | **Date**: 2027-01-01 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `specs/005-settings-window/spec.md`

## Summary

"Settings" at the bottom of the side bar opens a small window with three switches: "Start with Windows", "Keep running in the tray" and
"Hardware acceleration". The switch for hardware acceleration leaves the side bar. With "Keep running in the tray" off, × ends the
application through the same code as "Exit".

Nearly everything exists: small windows, the switch, the settings file, reading and changing "Start with Windows", and "Exit". New are one
file for the window and one entry in the settings file. The findings are in [research.md](./research.md).

## Technical Context

**Language/Version**: Rust stable, edition 2024

**Primary Dependencies**: As before (`gpui-kit` =1.2.0, `windows` 0.101, `serde`, `toml`, `log`). Nothing new

**Storage**: One entry more in `settings.toml`. "Start with Windows" stays in Windows ([contract](./contracts/external-interfaces.md))

**Testing**: `cargo test`: the window and × in headless windows with the stand-in for the tray; "Start with Windows" on registry keys made for
the test. The real window: manual check ([quickstart.md](./quickstart.md))

**Target Platform**: Windows 10 and 11, 64-bit, with Voicemeeter Potato

**Project Type**: Desktop application, one executable

**Performance Goals**: A change in the tray menu is in the window within 1 second. Gone within 2 seconds after ×, when it ends the application

**Constraints**: Constitution v2.1.0. No repeated reading of the registry: the user does not want polling

**Scale/Scope**: One window with three switches, one button, one tick box that becomes a switch

## Constitution Check

*Checked before research and again after design, against constitution v2.1.0.*

| Principle | How the plan meets it | Result |
|---|---|---|
| I. Protect ears and speakers | No sound setting is written | Pass |
| II. Voicemeeter is the core | Nothing of Voicemeeter is shown or kept | Pass |
| III. Thin wrapper over the Remote API | Nothing new is read or written | Pass |
| IV. Configuration is a plain file | What × does is in `settings.toml`. "Start with Windows" is a setting of Windows; the window asks Windows and keeps nothing in a file | Pass |
| V. Testable without audio hardware | All of it runs in tests without Voicemeeter | Pass |
| VI. Simple and observable | No new dependency. Changes are logged as `name: old → new` | Pass |
| User interface: GPUI only | The window and its switches are GPUI | Pass |
| Undocumented Windows interfaces | None new. The one of spec 004 stays in `startup.rs` | Pass |

## Project Structure

### Documentation (this feature)

```text
specs/005-settings-window/
├── spec.md
├── plan.md                      # This file
├── research.md
├── data-model.md                # The three settings and what × does
├── quickstart.md
├── contracts/external-interfaces.md
├── checklists/requirements.md
└── tasks.md                     # Made by /speckit-tasks
```

### Source Code (repository root)

```text
src/
├── settings_window.rs   # New: the window with the three switches
├── app.rs               # "Settings" in the side bar, × asks the setting, the switch leaves the side bar
├── settings.rs          # keep_in_tray
├── startup.rs           # Used by the window too; its test key can be used by other tests
├── tray.rs              # Tells the application when its menu changed "Start with Windows"
├── properties.rs        # The tick box becomes a switch
└── main.rs              # Names the new file
```

**Structure Decision**: One new file, as for every other small window. `Shell` in `app.rs` opens it, because it has the tray, the settings and
what this run draws with.

## Design

### The window

- `Shell` keeps the handle of the window. "Settings" brings an open one to the front, as `MixerPage::open` does for the other small
  windows. A second click while it is still opening does nothing.
- It uses `properties::window_options`, so it looks and closes like the others: hiding or ending the main window closes it.
- One row per setting: the name and the line that explains it on the left, the switch on the right. Texts: [contract](./contracts/external-interfaces.md#texts).
- A failed change shows the reason in the window, as a status text that a screen reader reads, like the results in the properties. A switch shows what is stored, so it stays where it was by itself.
- Escape closes the window. It has the focus from the start, so that Tab and Escape work without a click.

### Start with Windows

- The window reads it when it opens, each time it comes to the front, and after its own change.
- The tray menu runs on a thread of its own. After it has changed the setting it sends a new event, `Event::Startup`, on the channel that
  already carries "Open" and "Exit", and `Shell` lets an open settings window read again. A second way to the same value would be reading it
  again and again; the user does not want that.

### What × does

- `Shell::may_close` hides the window only if there is an icon **and** the setting is on. Otherwise it does what "Exit" does.
- Today "Exit" also opens the window when there is a question. × without an icon does not, so a question after "Close window" on the
  taskbar could wait in a minimised window. Both use one function now, and the question is always seen; without any icon the
  window is brought to the front directly.
- Everything else that ends or hides stays: "Exit", a second start, signing out, the rule of 30 seconds without an icon.

### Hardware acceleration

- The switch and its text move out of `Shell::acceleration`, which is deleted. What this run draws with is given to the window when it opens.
- The text is "To apply it, choose Exit in the menu of the tray icon and start the app again." It is right whatever × does.

### Earlier documents

Brought into line while building: what × does in spec 001, 003 and 004, and the entry in the
[contract of the settings file](../001-mixer-page/contracts/settings-and-log.md).

## Risks

None needs a test before the rest is built. Two things are only seen on the real screen, in [quickstart.md](./quickstart.md): the focus after
opening (Escape and Tab at once), and the window following the tray menu.

## Complexity Tracking

No deviations.
