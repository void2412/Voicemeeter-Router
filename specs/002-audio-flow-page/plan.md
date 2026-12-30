# Implementation Plan: Audio Flow Page

**Branch**: `002-audio-flow-page` | **Date**: 2026-12-30 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `specs/002-audio-flow-page/spec.md`

## Summary

A second page that shows every route as a line, from applications and microphones through strips and buses to the output
devices, and lets the user make routes by dragging. Lines that carry sound show moving dots.

Almost everything it needs exists since the Mixer page: reading and writing Voicemeeter, applications with their volume and
device, waiting applications, icons, sliders with moving bars. New are the picture itself, the rules for what may be dropped
where, the volume of output devices, and the two "Add" buttons. The findings are in [research.md](./research.md).

## Technical Context

**Language/Version**: Rust stable, edition 2024

**Primary Dependencies**: As before (`gpui-kit` =1.2.0, `windows` 0.101, `serde`, `toml`, `log`). No new ones

**Storage**: Three additions to `settings.toml` ([contract](./contracts/external-interfaces.md))

**Testing**: `cargo test` with the existing fakes; page tests in a headless window; manual check ([quickstart.md](./quickstart.md))

**Target Platform**: Windows 10 and 11, 64-bit, with Voicemeeter Potato

**Project Type**: Desktop application, one executable

**Performance Goals**: Outside changes visible within 1 second; dots start and stop within half a second; never more than 50 ms
between two 20 ms steps, also while dragging

**Constraints**: Constitution v2.1.0. No writes without a user action. Making or removing a route writes no level or mute

**Scale/Scope**: One page; about 20 sources, 8 strips, 8 buses, 8 devices, 92 lines

## Constitution Check

*Checked before research and again after design, against constitution v2.1.0. Repeated on 2026-12-30 for the extended
specification: same results.*

| Principle | How the plan meets it | Result |
|---|---|---|
| I. Protect ears and speakers | Strip and bus sliders go through the Mixer page's functions, which clamp and fade. Routing writes no level or mute. Windows volumes end at 100% | Pass |
| II. Voicemeeter is the core | Lines are worked out from what Voicemeeter and Windows report. After a failed write the real route is shown | Pass |
| III. Thin wrapper over the Remote API | No new parameters | Pass |
| IV. Configuration is a plain file | Three additions to the same file; wrong entries are named | Pass |
| V. Testable without audio hardware | All rules are in `flow.rs`, without window or Windows code, and run against the existing fakes | Pass |
| VI. Simple and observable | No new dependency; every write is logged by the existing functions | Pass |
| Undocumented Windows interfaces | None new. The one that moves applications stays in `device_names.rs` | Pass |

## Project Structure

### Documentation (this feature)

```text
specs/002-audio-flow-page/
├── spec.md
├── plan.md                      # This file
├── research.md
├── data-model.md                # Items, lines, what a drop does
├── quickstart.md
├── contracts/external-interfaces.md
├── checklists/requirements.md
└── tasks.md                     # Made by /speckit-tasks
```

### Source Code (repository root)

```text
src/
├── flow.rs          # New: items, lines, what a drop or removal does, which lines carry sound. No window code
├── flow_page.rs     # New: the four sections, dragging, the layer with the lines
├── controls.rs      # New, moved out of mixer_page.rs: sliders, mute button, moving bars
├── app.rs           # Switching pages; listening also while Audio Flow is shown
├── mixer_page.rs    # Uses controls.rs; opens the windows for both pages; closes its strips when the user leaves it
├── mixer.rs         # Both sides of an ASIO input at once; loudness before the bars smooth it
├── programs.rs      # Playback devices with their volume, beside the microphones
├── sources.rs       # Volume of an application on all its devices at once; none for KS microphones
├── main.rs          # Names the three new files
├── outputs.rs       # The window for adding also without a strip, and for "Add Output"
└── settings.rs      # Optional strip, added inputs and outputs
```

**Structure Decision**: The same single package. `controls.rs` is made by moving code that both pages need: slider with bar, mute
button, tiles, messages. It is not a new layer. The Mixer page draws the name, position, format and Fx button of a strip or bus
for both pages, because it also opens their windows.

## Design

### Lines and dots

- The page notes where it has drawn each item. A layer over the page draws the curves between them and the dots, as the moving
  bars are drawn now. The page itself is only drawn again when something else than sound changes.
- Curves are kept until an item moves, a section is scrolled or a route changes.
- The path of the item under the mouse stands out: from there only to the right for what it feeds, only to the left for what
  feeds it. Going both ways at once would light up nearly everything, because most strips share a bus.
- An item that is scrolled out of sight has its lines end at the edge of its section.
- Dots run at 30 pictures a second, only while a line carries sound, the page is shown and the window is not minimized.
- If animations are off in Windows, lines with sound are brighter and thicker instead.
- A click within 6 pixels of a line selects the nearest one. A small button in its middle and the Delete key remove it. What is
  lost by that is written beside the button.

### Dragging

- Items are dragged by their icon or name, as on the Mixer page, so that the slider stays usable.
- While dragging, items of the next section that accept it are marked and the others are dimmed. The label beside the mouse
  says what would be replaced, or why the drop is not possible.
- The order and number of items is frozen until the drag ends. Losing Voicemeeter ends the drag.
- A small connector on the right edge of each item opens a list of the next section with check marks, for the same routes
  without dragging. A row says what choosing it would replace, or why it is not possible.
- A click on a name opens its window; a drag that starts there does not.

### Strips, buses and their windows

- A strip or bus is drawn from the same parts as its heading on the Mixer page.
- The windows for the name, the effects and the output device are opened by the Mixer page for both, so each exists once.
- The window for adding has a mode without a strip, and "Add Output" uses the same window with the output devices. It then
  only writes to the settings, never to Voicemeeter or Windows. Open windows are kept by strip, bus or neither.
- A small × takes a device or an added application off the page at any time. A device in use is also cleared from the strips or
  buses that use it, and the tooltip names them first. The window for adding can do the same for what is not in use.
- Whether an added application's file still exists is checked in the background, where its icon is read. If the application
  runs from another file now, as after an update, that one is saved.

### Volumes

- Strip and bus sliders are the ones of the Mixer page, so both pages always agree.
- Every slider has a moving bar. Input and output devices are measured by Windows, strips and buses by Voicemeeter.
- An application has one slider here and may have several on the Mixer page. A change here applies to all its devices.

### Pages

- The sidebar switches between the pages. Both stay in memory, so windows and lists opened from them survive.
- Leaving the Mixer page closes its open strips, as the user asked.

### Size

A strip takes about as much room as on the Mixer page. All 8 fit into the window at its usual size; a bus is one line higher,
so that section scrolls on smaller windows.

## Risks to Test First

| Question | Expected | If not |
|---|---|---|
| Does Windows report a changed volume of a playback device through the notifications already used? | No, tested (`research.md` 4) | Done: `IAudioEndpointVolumeCallback` is registered for each playback device and microphone |
| Is the whole page as light as the lines alone? | Below 10% of one core with sound | Fewer dots, or 20 pictures a second |

## Complexity Tracking

No violations.
