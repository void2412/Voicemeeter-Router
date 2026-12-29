# Implementation Plan: Mixer Page

**Branch**: `001-mixer-page` | **Date**: 2026-12-29 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `specs/001-mixer-page/spec.md`

## Summary

Build the first version of the application: one window with a title bar, a sidebar and the Mixer page, a grid
of 8 strips by 8 buses that shows and changes Voicemeeter Potato's routing, levels, mutes, output devices
and names.

One Rust program reads all mixer values from Voicemeeter's Remote API many times a second and draws them with
GPUI. It keeps no copy of its own that could disagree with Voicemeeter: a control writes to Voicemeeter, and
the page shows what Voicemeeter then reports. Windows device names are read and changed through one small
module. Findings behind these choices are in [research.md](./research.md).

## Technical Context

**Language/Version**: Rust stable, edition 2024 (1.100.1 installed)

**Primary Dependencies**:

| Crate | Needed for | Why existing code or Windows is not enough |
|---|---|---|
| `gpui-kit` =1.2.0 (brings in official `gpui` 0.3.0) | Title bar, sliders, text fields, drop-down lists, dialogs, tooltips | GPUI itself has no sliders or text fields. This library is built on GPUI, so it is not another GUI toolkit |
| `windows` 0.101 | Loading Voicemeeter's DLL, finding its folder, Windows device names | Rust's standard library does not cover these |
| `windows-core` 0.101 | Receiving Windows' device notifications | The `windows` crate's macro for this refers to it by name. It is already part of `windows` |
| `serde` 1, `toml` 1.2 | The settings file (constitution, Principle IV) | The standard library reads no structured text format |
| `log` 0.4 | Change log | Already used by GPUI, so both write to the same log |

Development only: `gpui-kit` with its `test-support` feature.

**Storage**: `%APPDATA%\Voicemeeter Router\settings.toml` and `voicemeeter-router.log` beside it
([contract](./contracts/settings-and-log.md))

**Testing**: `cargo test` with fakes for Voicemeeter and for Windows device names; page tests in a headless
window; a manual smoke test with real Voicemeeter ([quickstart.md](./quickstart.md))

**Target Platform**: Windows 10 and 11, 64-bit, with Voicemeeter Potato installed

**Project Type**: Desktop application, one executable

**Performance Goals**: Outside changes visible within 1 second (target 50 ms for Voicemeeter's own values);
never more than 50 ms between two 20 ms steps, also while dragging with 80 sliders on the page

**Constraints**: Levels stay within -60 to +12 dB; changes over 6 dB are faded; no writes without a user action;
no administrator rights at start; only `VoicemeeterRemote64.dll` is used to control Voicemeeter

**Scale/Scope**: One window, one page, 8 strips x 8 buses, 16 Windows devices

## Constitution Check

*Checked before research and again after design, against constitution v2.1.0.*

| Principle | How the plan meets it | Result |
|---|---|---|
| I. Protect ears and speakers | One function clamps every level before it is written. Buses use `FadeTo` for changes over 6 dB. Per-bus strip levels have no `FadeTo` and are faded by the application. Mute and send writes never touch a level | Pass, one deviation below |
| II. Voicemeeter is the core | The page shows the last values read. After a failed write the error is shown and the values are read again. When disconnected, the grid is replaced and nothing is written | Pass |
| III. Thin wrapper over the Remote API | Only `VoicemeeterRemote64.dll`; parameter names are Voicemeeter's own ([contract](./contracts/external-interfaces.md)) | Pass |
| IV. Configuration is a plain file | One TOML file; a wrong entry stops loading and is named | Pass |
| V. Testable without audio hardware | Two small interfaces, `Remote` and `DeviceNames`, each with a fake | Pass |
| VI. Simple and observable | One executable (19 MB in a test build, only Windows' own DLLs); dependencies justified above; every write logged as `parameter: old → new` | Pass |
| Technical constraints | Rust, GPUI, Potato only; strip and bus counts checked against the running edition | Pass |
| Undocumented Windows interfaces | One undocumented device property is read to find each device. An undocumented interface for renaming is only a fallback. Both stay inside `device_names.rs` | Pass, justified below |

Checked again after the analysis of 2026-12-29: no other deviations.

## Project Structure

### Documentation (this feature)

```text
specs/001-mixer-page/
├── spec.md
├── plan.md                      # This file
├── research.md                  # Decisions and what was measured
├── data-model.md                # Values, limits and states
├── quickstart.md                # How to build, run and check it
├── contracts/
│   ├── external-interfaces.md   # Voicemeeter parameters and Windows devices used
│   └── settings-and-log.md      # File formats
├── checklists/requirements.md
└── tasks.md                     # Build steps
```

### Source Code (repository root)

```text
Cargo.toml
.cargo/config.toml       # Builds one standalone executable
src/
├── main.rs              # Start, window, logging
├── app.rs               # Title bar, sidebar, reading loops, connection messages
├── mixer_page.rs        # Grid, headings, cells, sound level bars
├── properties.rs        # Window of a strip or bus: name, Windows format and buffer
├── buffers.rs           # Buffers of the virtual devices, with the restart of Voicemeeter they need
├── programs.rs          # Applications and microphones in Windows, with their volume
├── sources.rs           # Which of them belong to which strip
├── icons.rs             # The icons to choose from
├── effects.rs           # Window of a strip or bus: its sound effects
├── outputs.rs           # Window of A1-A5: the output device, and the ASIO patch
├── instance.rs          # A new application closes the one before it
├── words_dialog.rs      # Changing "Strip" and "Bus"
├── mixer.rs             # Values, clamping, fades, levels, names; no window or Windows code
├── remote.rs            # `Remote` interface, the DLL, and its fake
├── device_names.rs      # `DeviceNames` interface, Windows, and its fake
├── settings.rs          # Settings file
└── logfile.rs           # Log file
vendor/
└── gpui_renderer_d3d11/ # GPUI's drawing package, changed so that it can work without the graphics card
```

**Structure Decision**: One package with one file per responsibility. Tests sit in the file they test. All
rules live in `mixer.rs`, so they run without Voicemeeter, Windows audio or a window. The later pages add
their own `*_page.rs` and reuse the rest.

## Design

### Reading and writing

1. Every 20 ms the application asks Voicemeeter whether something changed. If so, it reads all values again.
   A full read took 0.24 ms at most in testing, so no partial updates are needed.
2. A control only records what the user wants. The next 20 ms step writes it, so a fast drag causes at most 50
   writes a second for each control.
3. A written value is compared with what Voicemeeter reports. If it does not match in time, an error is shown
   and the control returns to the reported value. The time limits are in
   [data-model.md](./data-model.md#pending-change).
4. A control shows what the user asked for until Voicemeeter confirms it or the time limit passes. So a slider
   does not jump back while it is held or while a fade runs.
5. The ten VAIO extensions are read with everything else in step 1. One that is off goes through the same change as
   a click by the user, so it is written, confirmed, logged and reported in the same way.
6. The output device list and Windows' device names are read in the background at start, and again when
   Windows reports that an audio device or its name changed (`IMMNotificationClient`). Several reports within
   200 ms cause one reading; a report during a reading causes another one. Reading in the main loop would make
   the window stutter, because the device list took 80 ms in testing.
7. If two 20 ms steps are more than 50 ms apart, a warning is logged. This is how the performance goal is
   checked.

### Levels

- Voicemeeter has one level per strip and bus (`GainLayer`), and no other volume for a strip. The application
  splits it into two faders, the strip's and the cell's, which do not move each other. Their sum, limited to -60
  to +12 dB, is what Voicemeeter gets. Either of them at 0% means -60 dB.
- Voicemeeter stays the source of truth (Principle II). If it reports a level that is not the sum, the cell's
  fader moves to match; the strip's moves only if the cell could not reach that level otherwise.
- The positions are settings of the application (Principle IV). They are stored a second after the last
  movement, and never written to Voicemeeter at start.
- Per-bus levels move at most 4.8 dB per step, so the full range takes 15 steps, or 0.3 seconds. Buses use
  `FadeTo` with 300 ms for changes over 6 dB. If a bus fader moves again while its fade runs, a new `FadeTo`
  is sent, so the level carries on from where it is and never jumps.

### One application at a time

A named Windows mutex belongs to the running application. A new one sets a named event, on which the running one waits
without polling, and takes over when Windows frees the mutex. That happens when the old process has ended, so after it
has logged out of Voicemeeter and saved its settings.

### Names

- Each virtual device is recognised by its fixed pin number in the driver, not by its name, so it is still
  found after a rename.
- Renaming writes the Voicemeeter name first, waits until Voicemeeter reports it, then gives Windows the
  reported name. If Voicemeeter shortens a long name, both places still match.
- The properties window says that programs may need their device selected again, and has a checkbox for keeping the
  names in Windows the same. It applies to all strips and buses and is stored at once.
- `Shell::keep_names_equal` compares both names once a second and renames in Windows what has differed in two
  comparisons in a row. This covers a rename in Voicemeeter, one in Windows, and the first seconds after the start.

### Page

- Headings stay in place while the cells scroll. A strip heading shows, for example, "Overhead Mic" with
  "Strip 1 · Hardware In 1" below it.
- The general words and the rename choice open from a button in the title bar, because the sketch has no place
  for settings.
- Dark colours, as in the user's later pictures.

## Risks to Test First

These need a real change on the user's computer, so they were not tested during planning. They are the first
tasks, and each has a fallback.

| Question | Expected | If not |
|---|---|---|
| Can a device be renamed without administrator rights? | Yes. Opening the device names for writing worked as a normal user | Use the interface Windows' own sound settings use (undocumented, same module). If that fails too, ask for administrator rights only when renaming |
| Does writing one per-bus level leave the other 7 alone in Voicemeeter's default slider mode? | Yes | Tell the user, and offer to switch Voicemeeter to relative mode. `Option.SliderMode` must then first be added to the [contract](./contracts/external-interfaces.md) |
| Is a new name shown by Windows at once? | Yes | Tell the user when it will appear |

## Complexity Tracking

| Violation | Why Needed | Simpler Alternative Rejected Because |
|-----------|------------|-------------------------------------|
| Principle I requires `FadeTo` for changes over 6 dB. Per-bus strip levels are faded by the application instead | The Remote API documents `FadeTo` only for a strip's or bus's main slider, not for `GainLayer` | Writing the level at once would be the sudden jump the principle forbids. Using the main slider's `FadeTo` would change the level in all 8 buses |
| An undocumented Voicemeeter parameter, `Bus[i].device.type`, is read | It is the only way to tell which of several devices with the same name is in use. It is only read | Without it, the same name would be marked in every section, which is also what happens if it is missing |
| Principle III allows only the Remote API. The buffer of a virtual device is written to Voicemeeter's own registry values instead, and Voicemeeter is restarted | The user asked for it, and the Remote API has no parameter for it. It is written only while Voicemeeter is closed, only after "Apply", and only in `buffers.rs`. All settings are saved before and compared after | Leaving it to Voicemeeter's menu, which the user did not want. Sending it to the driver directly: not documented, and the licence forbids finding out how |
| An undocumented Windows device property is read to find the device of each strip and bus | It is the only value found that names the driver's pin and stays the same after a rename. If it is missing, nothing is renamed | Names change with this very feature. Windows' device ids differ on every computer and after a driver reinstall. The order of a list is not guaranteed |
| An undocumented Windows interface (`IPolicyConfig`) sets the default format of a Voicemeeter device | Windows has no documented way to set it, and the user asked for it. It is used only for this, only for Voicemeeter's own devices, only after "Apply", and stays inside `device_names.rs`. The format is read back afterwards | Opening the Windows sound panel instead: it cannot be opened at one device's format reliably, and the user asked for the list in the application |
| An undocumented Windows interface (`AudioPolicyConfig`) gives an application its playback device | Windows has no documented way, and the user asked to add applications to strips. It is what the Windows settings and EarTrumpet use, is only called after a click or for a waiting application, and is read back afterwards | Changing the default device of Windows would move all applications |
| Fallback only: an undocumented Windows interface for renaming | Microsoft's documentation says applications cannot change device names, although Windows allowed opening them for writing | The documented way is tried first. The fallback is used only if that test fails |
