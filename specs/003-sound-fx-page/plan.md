# Implementation Plan: Sound Fx Page

**Branch**: `003-sound-fx-page` | **Date**: 2026-12-30 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `specs/003-sound-fx-page/spec.md`

## Summary

A third page where the user makes named sound settings, such as an equalizer called "Clear voice", and saves them. The
window behind the Fx button of each strip and bus switches them on and off there. Switching off brings back what Voicemeeter
had before.

The window, the button and the way values are written, confirmed and logged exist since the Mixer page. New are the page, the
rules for each kind of effect, changes that need several steps, and the values to bring back. The findings are in
[research.md](./research.md).

## Technical Context

**Language/Version**: Rust stable, edition 2024

**Primary Dependencies**: As before (`gpui-kit` =1.2.0, `windows` 0.101, `serde`, `toml`, `log`). No new ones

**Storage**: Two additions to `settings.toml` ([contract](./contracts/external-interfaces.md#settingstoml))

**Testing**: `cargo test` with the existing fake of Voicemeeter, which gets the new parameters; page and window tests in a headless
window; manual check ([quickstart.md](./quickstart.md))

**Target Platform**: Windows 10 and 11, 64-bit, with Voicemeeter Potato

**Project Type**: Desktop application, one executable

**Performance Goals**: An item is heard within 1 second after switching, an edit within 0.2 seconds, apart from the 0.3 seconds of a
gradual change. Changes in Voicemeeter are shown within 1 second. A list of 100 items appears within 0.2 seconds. Never more than
50 ms between two 20 ms steps

**Constraints**: Constitution v2.1.0. Nothing is written without a user action. The earlier values are saved before the first write

**Scale/Scope**: One page, one window for each of 16 strips and buses, 12 types, up to about 100 items. The largest change is a bus
equalizer with 241 values

## Constitution Check

*Checked before research and again after design, against constitution v2.1.0.*

| Principle | How the plan meets it | Result |
|---|---|---|
| I. Protect ears and speakers | No volume slider is written and nothing is unmuted. Every value is limited to its range first. Equalizer bands, compressor and limiter change gradually over 0.3 seconds, in the application, because `FadeTo` exists only for the main sliders | Pass |
| II. Voicemeeter is the core | "On" is worked out from what Voicemeeter reports. The stored use is what the user asked for, not a copy of the state; it is never written by itself. The values to bring back are never shown as the state. After a failed write the reported state is shown. Sound is only processed by Voicemeeter | Pass |
| III. Thin wrapper over the Remote API | Documented parameters only, with their own names. The network protocol that could tell about C5 is not used | Pass |
| IV. Configuration is a plain file | Items and uses are in `settings.toml`, readable, with errors that name the entry | Pass |
| V. Testable without audio hardware | All rules are in `fx.rs` and `mixer.rs`, without window code, and run against the fake. What needs the real one is in the quickstart | Pass |
| VI. Simple and observable | No new dependency. Every value is logged with its old and new value | Pass |

## Project Structure

### Documentation (this feature)

```text
specs/003-sound-fx-page/
├── spec.md
├── plan.md                      # This file
├── research.md
├── data-model.md                # Types and ranges, uses, stages of a change
├── quickstart.md
├── contracts/external-interfaces.md
├── checklists/requirements.md
└── tasks.md                     # Made by /speckit-tasks
```

### Source Code (repository root)

```text
src/
├── fx.rs            # New: types, ranges, where they fit, their parameters, stages, on or changed. No window code
├── fx_page.rs       # New: kinds, list, editor, equalizer curve
├── effects.rs       # The window: the user's items with switches, buses for reverb and delay, "Add effects"
├── mixer.rs         # Reads the parameters in use; carries out changes in stages, with a pace
├── settings.rs      # Items and uses, and their checks when loading
├── app.rs           # The page in the sidebar; asks about unsaved changes before leaving or closing
├── mixer_page.rs    # Mark and tooltip of the Fx button, for both pages; hands the window what it needs
├── remote.rs        # The fake gets the new parameters
└── main.rs          # Names the two new files
```

**Structure Decision**: The same single package. `fx.rs` has the rules and `fx_page.rs` draws, as `flow.rs` and `flow_page.rs` do.

## Design

### Values and changes

- `fx.rs` turns an item and a strip or bus into a list of parameters with values. Switching on, comparing, editing and
  bringing back all use this one list.
- The mixer already keeps what was asked, writes it, waits until it is confirmed, repeats it after a new login and logs it. A
  change of an effect is a list of stages on top of that. The next stage begins when the last one is confirmed.
- The range and the pace, at once or in 15 steps, are part of each asked value. The rules for volume sliders, which go by "Gain"
  in the name, do not apply to effects.
- A slider that moves on during a gradual change gives a new target, and the change continues from where it is.
- The mixer reads only the parameters of places that have a Use, `Pitch.On` with a noise remover, and the bus switches of
  reverb and delay. When an item is switched on, the values of its place are read once, directly before.
- Order for safety: read the earlier values, save them in the settings file, then write to Voicemeeter. When switching off, they
  leave the file only after Voicemeeter has confirmed them.
- An error is shown once for each change, not once for each of up to 241 values.

### The page

- "Rename" changes the name in the header; "Edit" changes the values. A new item has both.
- Seven buttons for the kinds, a sentence that explains the chosen one, the "Add" button, then the list. The list scrolls;
  what is above it stays.
- An item shows its name, its type if the kind has several, where it can be used, where it is on, and "Edit", "Rename" and "Delete".
- The editor opens inside the list, at the place of the item, as in the [picture](./sound-fx-page-proposal.png). Only one is open.
- "Add Effect" and "Add Equalizer" ask for the type first.
- Every value has a slider and shows its number, with a short explanation. The equalizer has a curve with 6 numbered points that
  can be dragged, and below it the shape, frequency, level and Q of each band. The keyboard uses these.
- Compressor and Noise Gate have a switch between "Amount" and "Details".
- A new item, or one that is on nowhere, says that it is not heard, and how to hear it.

### The effects window

- The items that fit, grouped by kind, each with a switch. Kinds without an item are listed below with their explanation, as now, so
  the window still shows what is possible.
- An item that was changed in Voicemeeter says so and has "Set again" and "Switch off".
- Below a Reverb or Delay that is on: 8 switches for the buses, the note that they count for all strips, for Delay the note
  about its echoes and C5, and a warning while all are off.
- "Add effects" brings the main window to the front with the Sound Fx page.

### The Fx button

- If at least one item is on, the button is filled and has a small dot. Its tooltip and its name for screen readers list the items,
  also those that were changed in Voicemeeter, marked as such. These alone do not fill the button.

### Unsaved changes

- Leaving the page, choosing another kind or item, and "Exit" in the tray menu (closing the window, if there is no icon or the user chose that it ends the application) ask "Save", "Discard" or "Cancel" if there is something
  unsaved. Discarding also brings the saved values back where the item is on; the window closes when they are confirmed, or after
  2 seconds.
- Starting the application a second time closes the first one without a question, because the second one waits only 5 seconds for it.

## Risks to Test First

Tested on 2026-12-30 on the real Voicemeeter, with the user's permission. Details are in [research.md](./research.md).

| # | Question | Result |
|---|---|---|
| 1 | Do 241 values at once arrive, and are they reported exactly as written? | Yes, after 11 ms (240 values), within 0.001 |
| 2 | Can Noise Remover and Voice Changer be on together? Does the amount of compressor and gate change their details, and come back? | Yes, if `Pitch.On` is written again after the noise remover. The amount sets the details by simple rules |
| 3 | Is a bus that takes back 10 of the reverb louder than the reverb itself? | No. It is about as loud as the sound sent there |
| 4 | Does Voicemeeter's Q mean the same as in the usual formulas? | No, but with a conversion the curve is right within 0.2 dB |
| 5 | Are values outside -12 to +12 dB, set by hand, written back correctly? | Yes, from -36 to +18 dB |

New: a Delay is silent while all echoes are off in Voicemeeter's own delay settings, as they are now. The application cannot see
or change this, so it says so beside each Delay item.

Left for the manual check, because it needs ears: gradual changes, and whether the voice changer has a gap when the noise
remover changes.

## Complexity Tracking

No violations.
