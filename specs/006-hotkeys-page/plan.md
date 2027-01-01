# Implementation Plan: Hotkeys Page

**Branch**: `006-hotkeys-page` | **Date**: 2027-01-01 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `specs/006-hotkeys-page/spec.md`

## Summary

A page "Hotkeys" lists hotkeys that are edited directly in their lines: action, keys, and what they apply to. Windows reports keys and mouse
buttons to a small thread of the application ("raw input"), whatever program is in front. Rules without any Windows code decide what a press
or release does, and the existing `Mixer` writes the mute.

For programs that run as administrator, the same thread code runs in a second process with administrator rights. It is a copy of the
executable in `Program Files`, started by a task of Windows' Task Scheduler, which is made once with the user's permission. The two
processes exchange only key codes. The findings are in [research.md](./research.md).

## Technical Context

**Language/Version**: Rust stable, edition 2024

**Primary Dependencies**: As before (`gpui-kit` =1.2.0, `windows` 0.101, `serde`, `toml`, `log`). No new crate; more features of `windows`: raw
input, keyboard and mouse, Task Scheduler and what it needs

**Storage**: Hotkeys in `settings.toml`. The task and the copy in `Program Files` exist only while the switch for administrator programs is on;
Windows is asked for them ([contract](./contracts/external-interfaces.md))

**Testing**: `cargo test`: rules, key names and the choosing of keys without Windows; the page in headless windows with a stand-in for the
keys. Real keys, the lock screen and administrator programs: manual check ([quickstart.md](./quickstart.md))

**Target Platform**: Windows 10 and 11, 64-bit, with Voicemeeter Potato

**Project Type**: Desktop application, one executable

**Performance Goals**: Mute written within 0.1 seconds after the press or release (SC-002). At most 0.5% of one core more, hidden, with
hotkeys (SC-006)

**Constraints**: Constitution v2.1.0. No key is kept or logged except the chosen ones. No key is taken from the program in front. No repeated
asking for the state of keys, except while a chosen key is held

**Scale/Scope**: One page, 5 actions, 80 things to apply to (8 strips, 8 buses, 64 cells), a few dozen hotkeys

## Constitution Check

*Checked before research and again after design, against constitution v2.1.0.*

| Principle | How the plan meets it | Result |
|---|---|---|
| I. Protect ears and speakers | No level is written. Unmuting brings back the level from before; a cell gets the level it already has. Tests for each write | Pass |
| II. Voicemeeter is the core | Whether something is muted is always asked from `Mixer`. Without a connection nothing is written and nothing is made up for later | Pass |
| III. Thin wrapper over the Remote API | Only `Strip[i].Mute`, `Bus[i].Mute` and the sends `Strip[i].A1` to `B3`, through the existing functions of `Mixer`. The process with administrator rights does not touch Voicemeeter | Pass |
| IV. Configuration is a plain file | Hotkeys are readable entries in `settings.toml`; a wrong one is named. Whether administrator programs are included is a permission kept by Windows, as "Start with Windows" is; it is shown on the page and nothing else is kept for it | Pass |
| V. Testable without audio hardware | The rules know neither Windows nor Voicemeeter; keys come through a trait with a stand-in | Pass |
| VI. Simple and observable | One executable is shipped; the copy in `Program Files` is made by it. No new crate. Mutes are logged as every write | Pass |
| User interface: GPUI only | The page is GPUI. The thread's window is never shown | Pass |
| Undocumented Windows interfaces | None. Raw input, message filter and Task Scheduler are documented | Pass |

## Project Structure

### Documentation (this feature)

```text
specs/006-hotkeys-page/
├── spec.md
├── plan.md                      # This file
├── research.md
├── data-model.md                # Hotkeys, keys, what is held, and what each action does
├── quickstart.md
├── contracts/external-interfaces.md
├── checklists/requirements.md
└── tasks.md                     # Made by /speckit-tasks
```

### Source Code (repository root)

```text
src/
├── hotkeys.rs         # New: hotkeys as they are saved, and the rules for a press and a release. No Windows
├── keys.rs            # New: keys and their names, choosing keys, and the thread that Windows reports keys to
├── administrator.rs   # New: the copy, the task and the process with administrator rights
├── hotkeys_page.rs    # New: the page
├── app.rs             # The page in the side bar, what a hotkey does, muting before the end
├── settings.rs        # The hotkeys in the file, with their checks
├── fx_page.rs         # `place` is used by the page too; nothing changes
└── main.rs            # Names the new files; the arguments of the second process
```

**Structure Decision**: Four files, because each has a different reason to change and can be tested alone. `administrator.rs` is separate, so
that everything with administrator rights can be read in one place.

## Design

### From a key to a mute

```text
Windows → thread in keys.rs → channel → Shell → rules in hotkeys.rs → Mixer → Voicemeeter
          (only chosen keys)            (as for the tray)             (next step, at most 20 ms)
```

- The thread has a window that is never shown. With at least one complete hotkey it asks Windows for raw input: of keyboards, and of mice only
  if a mouse button is used, because every movement would be reported too. Without a hotkey it asks for nothing (FR-020).
- A key that is not chosen is dropped as the first thing. Nothing else of it is looked at (FR-011).
- While a chosen key is held, and only then, the thread asks Windows every 100 ms whether it is still down. Other presses do not put that off, and a
  key that went down after the last question is left out once, because Windows may not know it yet. So a missed release is found within 200 ms. Windows says "up" when the screen is
  locked and when a program with more rights is in front. So one rule covers every release that is missed (FR-016).
  Such an "up" is reported as a guess: it mutes "Push to talk", and never unmutes anything.
- Ctrl, Shift, Alt and Win are there twice. Such a key is up when both are.
- Not on the thread of the tray icon: an open menu stops that one.

### The rules (`hotkeys.rs`)

- State: the held keys, the active hotkeys, and what "Push to mute" has muted itself. They ask through a function whether something is muted. Input: key down, key up (reported or guessed), new list, connected. Output: a list of
  commands, "mute this", "unmute this", "show this page". Tables in [data-model.md](./data-model.md#what-a-press-and-a-release-do).
- A hotkey begins only if the key just pressed is one of its keys. So releasing Ctrl of Ctrl+M does not begin a hotkey M.
- A mute can follow so soon that Voicemeeter still has to carry out what was written before. Then the report "muted" may be from before that, so it
  confirms the mute only after half a second. Otherwise a mute that Voicemeeter ignored would not be repeated. So whoever unmutes by hand within that half
  second is muted again. Only for muting: an unmute is never repeated for this reason. Each new change can be repeated once.
- `Shell` carries the commands out with `set_strip_mute`, `set_bus_mute` and `set_cell`, and looks for "connected" in its 20 ms step.

### Before the end

- `Shell` lets go of all active hotkeys and lets `Mixer` write once more, also if none is active: the last release may not be written yet. This happens when `Shell` goes away (×, "Exit") and when the application is
  told to quit (second start, signing out).
- After a crash, "Push to talk" stays open until the next start. Nothing in the application can prevent that.

### The page

- One line for each hotkey, edited in place: a choice for the action, a field for the keys, a button that names what it applies to, and a
  button to delete. "Add hotkey" adds a line "Toggle mute" without keys. Every change is saved at once with `Settings::change`; if that
  fails, the reason is shown and the hotkeys stay as they were.
- The button for "applies to" opens a grid below the line, with the strips and buses in the order of the Mixer page: headings are whole
  strips and buses, the fields between them are cells. Each is a button that is on or off. The user knows this grid already.
- Choosing keys: the field has the focus and takes all keys; the thread reports the combination when the first key is released. Escape,
  Tab, a click elsewhere, another window or another page end it without a change.

### Over programs that run as administrator (`administrator.rs`)

- **Switching on** starts the executable again with `--allow-keys` through Windows' permission window. That process copies the executable to
  `Program Files`, makes the task and ends. Its exit code says whether it worked.
- The process with administrator rights trusts nothing that a program without them could have prepared: it asks Windows for the folder of programs, not
  the environment, and deletes a task of this name before it makes its own, because an older one would keep its owner and its rights. The task belongs
  to the administrators, since an owner may always change rights. Windows is told not to add rights for the user by itself.
- **The task** runs the copy with `--watch-keys` and the highest rights, on demand only. The user may start it and not change it.
- **At the start** of the application the task is run, if it exists and there are hotkeys. The second process finds the window of the thread, reports
  itself, and gets the codes of the chosen keys. From then on only its reports count, so that no press counts twice. Choosing keys stays with the
  application, whose window is in front then.
- **Whenever the listener changes**, in both directions, held keys count as up, as a guess, and begin nothing again until they were released.
- **For a second after choosing keys** no press that the second process reports counts, because it may belong to the choosing and come late. Releases count.
- **If the second process says nothing** about a held key for 0.9 seconds, the key counts as up too, as a guess. The application cannot ask Windows itself then:
  Windows says "up" for everything over a program that runs as administrator.
- **It ends** with the application, because it waits for the end of that process. If it ends earlier, the application notices it in the same way and
  listens itself again.
- **Switching off** starts the executable with `--forbid-keys`, which ends the second process as the Task Manager would, and deletes the task and the copy. Windows asks for
  permission again, because these can only be deleted with administrator rights.
- `main` looks at these arguments before anything else: no settings, no Voicemeeter, no window library.

### Changes to the specification

Made with this plan: the left and right mouse button are never accepted (a click elsewhere has to end choosing), switching off asks for
permission too, an outdated copy after an update, and what remains visible to other programs (Assumptions).

## Risks

| Risk | How it is handled |
|---|---|
| A mouse that reports 1000 movements in a second costs more than SC-006 allows | Measured with the real code: 0.35% of one core ([research](./research.md) 1). Raw input stays |
| The task cannot be started without rights, or the rights cannot be limited as planned | The part for administrator programs is built last. If its first check with the user fails, User Story 5 is put off and the rest is complete |
| A mouse program sends its own keys (F13 to F24) in a way that raw input does not show | Checked with the user's mouse in the first manual check. MicTray, which works with it, uses raw input beside two other ways |
| Another program swallows a chosen key, such as a tool that remaps keys. Windows then calls it "up" although it is held | "Push to talk" would end after 0.1 seconds. Looked for in step 4 of the manual check, with the user's own tools running |
| Virus protection or a game's protection objects to a program that listens to keys | Only while hotkeys exist, only chosen keys, nothing hidden. Cannot be ruled out, and is not worked around |

## Complexity Tracking

No deviations.
