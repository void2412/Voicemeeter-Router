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
| `serde` 1, `toml` 1.2 | The settings file (constitution, Principle IV) | The standard library reads no structured text format |
| `log` 0.4 | Change log | Already used by GPUI, so both write to the same log |

Development only: `gpui-kit` with its `test-support` feature.

**Storage**: `%APPDATA%\Voicemeeter Router\settings.toml` and `voicemeeter-router.log` beside it
([contract](./contracts/settings-and-log.md))

**Testing**: `cargo test` with fakes for Voicemeeter and for Windows device names; page tests in a headless
window; a manual smoke test with real Voicemeeter ([quickstart.md](./quickstart.md))

**Target Platform**: Windows 10 and 11, 64-bit, with Voicemeeter Potato installed

**Project Type**: Desktop application, one executable

**Performance Goals**: Outside changes visible within 1 second (target 50 ms for Voicemeeter, 1 second for
Windows names); smooth dragging with 80 sliders on the page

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
| Undocumented Windows interfaces | Not used in the first choice. If the fallback is needed, it stays inside `device_names.rs` | Pass, see below |

After design: no new deviations.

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
└── tasks.md                     # Made by /speckit-tasks, not yet present
```

### Source Code (repository root)

```text
Cargo.toml
.cargo/config.toml       # Builds one standalone executable
src/
├── main.rs              # Start, window, logging
├── app.rs               # Title bar, sidebar, reading loop, disconnected message
├── mixer_page.rs        # Grid, headings, cells, renaming
├── words_dialog.rs      # Changing "Strip" and "Bus"
├── mixer.rs             # Values, clamping, fades, levels, names; no window or Windows code
├── remote.rs            # `Remote` interface, the DLL, and its fake
├── device_names.rs      # `DeviceNames` interface, Windows, and its fake
├── settings.rs          # Settings file
└── logfile.rs           # Log file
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
3. A written value is compared with what Voicemeeter reports. If it does not match within 500 ms, an error is
   shown and the control returns to the reported value.
4. While a slider is held, readings do not move it.
5. Windows device names are read once a second in the background.

### Levels

- A cell's fader is that strip's level for that bus (`GainLayer`).
- A strip's overall level is shown as the highest of its 8 levels. Moving it moves all 8 by the same amount, so
  the balance between buses is kept. This does not depend on Voicemeeter's slider mode, which by default would
  set all 8 to the same value.
- Upwards, the move stops when the highest level reaches +12 dB. Downwards, levels stop one by one at -60 dB.
  During one drag the original balance is remembered, so moving back restores it.
- Per-bus levels move at most 4.8 dB per 20 ms step, so the full range takes 0.3 seconds. Buses use `FadeTo`
  with 300 ms for changes over 6 dB.

### Names

- Each virtual device is recognised by its fixed pin number in the driver, not by its name, so it is still
  found after a rename.
- Renaming writes the Voicemeeter name first, then the Windows name. The first time, the user chooses between
  renaming in both places or only in Voicemeeter. The choice is stored and can be changed in the same dialog
  as the general words.
- Where the two names differ, the heading offers "Apply to Windows". The user's existing strip names will show
  this offer from the first start, because they have never been applied to Windows.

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
| Does writing one per-bus level leave the other 7 alone in Voicemeeter's default slider mode? | Yes | Tell the user, and offer to switch Voicemeeter to relative mode |
| Is a new name shown by Windows at once? | Yes | Tell the user when it will appear |

## Complexity Tracking

| Violation | Why Needed | Simpler Alternative Rejected Because |
|-----------|------------|-------------------------------------|
| Principle I requires `FadeTo` for changes over 6 dB. Per-bus strip levels are faded by the application instead | The Remote API documents `FadeTo` only for a strip's or bus's main slider, not for `GainLayer` | Writing the level at once would be the sudden jump the principle forbids. Using the main slider's `FadeTo` would change the level in all 8 buses |
| Fallback only: an undocumented Windows interface for renaming | Microsoft's documentation says applications cannot change device names, although Windows allowed opening them for writing | The documented way is tried first. The fallback is used only if that test fails |
