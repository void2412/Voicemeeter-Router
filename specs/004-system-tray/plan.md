# Implementation Plan: System Tray

**Branch**: `004-system-tray` | **Date**: 2026-12-31 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `specs/004-system-tray/spec.md`

## Summary

The application gets an icon beside the Windows clock. × hides the window and everything goes on; a click on the icon brings the
window back; "Exit" in its menu ends the application. The menu can also make it start, hidden, with Windows.

The window is really hidden, not closed and built again, so its pages keep their state and the work that runs without the user goes
on unchanged. The UI library has no tray icon, so a new file uses Windows' own functions for the icon and its menu, on a thread of
its own. The findings are in [research.md](./research.md).

## Technical Context

**Language/Version**: Rust stable, edition 2024

**Primary Dependencies**: As before (`gpui-kit` =1.2.0, `windows` 0.101 with one more part, `Win32_UI_Shell`, `serde`, `toml`, `log`). Two
packages that are already built as parts of the UI library become direct ones: `raw-window-handle` 0.6 and, only for building,
`embed-resource` 3 ([reasons](./research.md#7-new-direct-dependencies))

**Storage**: One addition to `settings.toml`. "Start with Windows" is kept by Windows ([contract](./contracts/external-interfaces.md))

**Testing**: `cargo test`: hiding, opening and exiting in a headless window with a stand-in for the tray; "Start with Windows" on a
registry key made for the test. The real icon and window: manual check ([quickstart.md](./quickstart.md))

**Target Platform**: Windows 10 and 11, 64-bit, with Voicemeeter Potato

**Project Type**: Desktop application, one executable

**Performance Goals**: Window back in less than 1 second. A lost connection on the icon within 5 seconds. Gone within 2 seconds after
"Exit". Hidden no more processor time than minimised

**Constraints**: Constitution v2.1.0. The application must never run without an icon or a window

**Scale/Scope**: One icon with two looks, one menu with three entries, one notification

## Constitution Check

*Checked before research and again after design, against constitution v2.1.0.*

| Principle | How the plan meets it | Result |
|---|---|---|
| I. Protect ears and speakers | No sound setting is written | Pass |
| II. Voicemeeter is the core | The icon shows the connection that the application already reads. Not connected is visible also without the window | Pass |
| III. Thin wrapper over the Remote API | Nothing new is read or written | Pass |
| IV. Configuration is a plain file | That the notification was shown is in `settings.toml`. "Start with Windows" is a setting of Windows, which only Windows can carry out; the application asks Windows for it each time and keeps no copy | Pass |
| V. Testable without audio hardware | The decisions are in `app.rs` and run in tests without a real tray | Pass |
| VI. Simple and observable | One executable: the icons are inside it. The two direct dependencies are already part of the build and are justified. Hiding, opening and "Start with Windows" are logged | Pass |
| User interface: GPUI only | The menu of the icon is Windows' own | Justified below |
| Undocumented Windows interfaces | One, the list of startup apps that the user switched off, is read in `startup.rs` only | Justified below |

## Project Structure

### Documentation (this feature)

```text
specs/004-system-tray/
├── spec.md
├── plan.md                      # This file
├── research.md
├── data-model.md                # Window, icon and startup states
├── quickstart.md
├── contracts/external-interfaces.md
├── tray-icon-proposal.png       # For the user to approve
├── checklists/requirements.md
└── tasks.md                     # Made by /speckit-tasks
```

### Source Code (repository root)

```text
assets/
├── app.rc           # New: names the two icons for the executable
├── icon.ico         # New: connected; also the icon of the window and of the file
└── icon-off.ico     # New: not connected
build.rs             # New: puts them into the executable
src/
├── tray.rs          # New: the icon, its tooltip, menu and notification, on a thread of its own; hides and shows the window
├── startup.rs       # New: whether Windows starts the application, and switching that
├── app.rs           # What ×, a click on the icon and "Exit" do; tells the icon about the connection
├── fx_page.rs       # The question about unsaved changes comes with "Exit", no longer with ×
├── settings.rs      # Whether the notification was shown
└── main.rs          # Starts the icon; "--hidden"; removes the icon at the end
```

**Structure Decision**: The same single package. `tray.rs` and `startup.rs` talk to Windows and decide nothing; `app.rs` decides.

## Design

### The icon and its menu

- A thread of its own has a small window that is never shown. Windows sends clicks on the icon there. So an open menu does not hold up
  the 20 ms steps of the application.
- The thread gives "open" and "exit" to the application, which waits for them without polling, as it does for the request of a second
  start. The application tells the thread when the connection changes.
- If the icon cannot be added, the thread tries again every second, because directly after signing in the taskbar may not be ready. When
  the taskbar says that it has restarted, the icon is added again.
- "Start with Windows" is read when the menu opens, so it is right even if the user has changed it in Windows.

### Hiding and opening

- × , Alt+F4 and "Close window" all ask the application first. If the icon is there, it closes the small windows, hides the main one and
  answers no. If it is not, everything is as today.
- A hidden window counts as not visible, which the application already uses for minimised: no drawing, no levels.
- Opening shows the window as it was. If its screen is gone, the function of Windows is used that also moves it onto a screen that is
  there. Then it comes to the front.
- With `--hidden` the window is made but not shown. The warning about other VAIO buffers (`tell_other_buffers` in `app.rs`) comes when it is
  first opened, because it goes away after 5 seconds and is not in the log. An error in the
  settings file is always shown.
- If the window is hidden and there is no icon for 30 seconds, it is shown. The application remembers itself that it has hidden the
  window: "not visible" is also true when minimised or on another virtual desktop.

### Unsaved changes on the Sound Fx page

- × does not ask any more, because nothing is lost: the page stays as it is, and an edit that is heard is still heard.
- "Exit" asks. For that the window opens first. "Cancel" keeps the application running with its window open.
- Without unsaved changes "Exit" only waits until Voicemeeter has the values of a change that has begun, as today, and opens nothing.

### Exit

- The icon goes first, then the rest ends as it does today. A second start and signing out end without a question, as today.

## Risks to Test First

These need the real Windows, and most make a window appear, so the user is asked before each run.

| # | Question | If not |
|---|---|---|
| 1 | Does the window come back complete and in front, 20 times, also from maximised, minimised, and after a hidden start? | Hide it by minimising and taking away its taskbar button |
| 2 | Does the library stop drawing while hidden, and does it use no more processor time than minimised? | Skip the redraw requests in `app.rs` while hidden |
| 3 | Do the two icons get into the executable beside what the UI library already puts there? | Load them from the program's own data and leave the file without an icon |
| 4 | Does a click on the icon give the application the right to come to the front, also with a full-screen game? | The taskbar button flashes |

## Complexity Tracking

| Violation | Why Needed | Simpler Alternative Rejected Because |
|-----------|------------|-------------------------------------|
| The menu is Windows' own, not drawn by GPUI | The spec asks for a menu beside the icon, with keyboard, Escape and a click elsewhere (FR-008, FR-014). Windows' menu has all of it | A GPUI window as a menu needs its own rules for place, focus and closing. The UI library's ready-made native menu is the same menu of Windows, but it would bring the main window to the front on every right-click. It is a part of Windows, not another toolkit |
| `startup.rs` reads and clears an entry that Microsoft does not describe (`StartupApproved`) | Without it the tick would be wrong after the user switched the application off in the Task Manager (FR-013) | Only the documented entry: the tick would say "on" while Windows does not start the application |
