# Research: System Tray

Findings of 2026-12-31. "Read" means read in the source code of the installed version; "measured" means tried on the user's Windows 11.

## 1. The icon

- **Decision**: Windows' `Shell_NotifyIconW`, in the behaviour of version 4, from a window of its own that is never shown.
- **Rationale**: GPUI 0.3.0 and GPUI Kit 1.2.0 have no tray icon (read). Microsoft strongly recommends version 4. It reports keyboard use
  as `NIN_KEYSELECT` and `WM_CONTEXTMENU`, with the place for the menu. In version 4 the usual tooltip needs `NIF_SHOWTIP`.
- The taskbar announces a restart with the message `TaskbarCreated`. Only ordinary top-level windows get it, not "message-only" ones. This
  is known behaviour that the search of today did not confirm; quickstart step 8 checks it.
- The user's MicTray does the same in Rust, with the same `windows` functions, and works on this computer.
- **Alternatives**: The packages `tray-icon` and `muda` do more than needed and would be new dependencies. The main window of GPUI cannot be
  used, because its messages belong to the library.

## 2. A thread of its own

- **Decision**: The icon's window and menu live on their own thread.
- **Rationale**: `TrackPopupMenu` does not return while the menu is open. On the main thread the 20 ms steps would run inside it.
- Events go through a standard channel. A background task waits for the next one, as `quit_when_replaced` in `main.rs` waits for a second start.

## 3. The menu

- **Decision**: Windows' popup menu, with "Open" as its default entry (bold) and a tick at "Start with Windows".
- **Rationale**: Keyboard, Escape, closing on a click elsewhere, the right place beside the taskbar and screen readers come with it.
- GPUI Kit has `NativeMenu`, which is the same menu (read). It calls `SetForegroundWindow` for the GPUI window, so a right-click would bring the
  main window forward, and it has no default entry.
- **Known limit**: The menu is light, also with a dark taskbar. Dark menus need functions that Microsoft does not describe. GPUI Kit uses them
  for its own menus, so this can be added if the user wants it.

## 4. Hiding and showing the window

- **Decision**: `ShowWindow(SW_HIDE)` and answer "do not close". To show: `ShowWindow(SW_SHOW)`, then GPUI's `activate_window`. Only if
  the window is on no screen: `GetWindowPlacement` and `SetWindowPlacement` instead.
- **Rationale**, all read in `gpui_platform_windows` 0.3.0:
  - `on_window_should_close` is asked for every way of closing (`WM_CLOSE`). If it answers no, nothing else happens.
  - `WM_SHOWWINDOW` makes the library report the window as not visible. `Shell` already stops levels, meters and dots then.
  - `activate_window` does not show a window that was hidden. It does place and show one that was opened with `show: false`. So the first
    opening after `--hidden` needs only this call.
  - There is no function in GPUI to hide one window, so the window's own number (`HWND`) is needed.
- A window that is snapped to a side of the screen has another normal place, so `SetWindowPlacement` would undo that. `SW_SHOW` keeps it.
- `SetWindowPlacement` moves a window that would be completely off the screens to where it can be seen (Microsoft's documentation).
- These calls send messages to the window at once. They must run outside an update of GPUI, as the library itself does.
- **Alternatives**: Closing the window and building it again would lose the state of the pages, and the loops for names and formats are tied
  to the window. Minimising without a taskbar button shows an animation towards a button that is not there.

## 5. Start with Windows

- **Decision**: A value "Voicemeeter Router" in `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` with `"<path>" --hidden`. It counts as on if it names
  this executable and is not switched off in `...\Explorer\StartupApproved\Run`.
- **Rationale**: `Run` is documented and needs no administrator. When a user switches an app off in the Task Manager or the Settings, Windows leaves
  `Run` as it is and notes it in `StartupApproved`.
- **Measured** (counted without names): 18 values with 12 bytes each. 12 begin with 02 (on), 6 with 03 (off). 2 programs in `Run` have none. Several
  independent descriptions say the same about 02 and 03; Microsoft describes neither.
- So: the first byte 03 means off; anything else, or no value, means on. Switching on writes `Run` and deletes the note. Switching off deletes both.
- **Alternatives**: A shortcut in the Startup folder has the same note in another place. A scheduled task is not in the list of startup apps.

## 6. The first-time notification

- **Decision**: The notification of the tray icon itself (`NIF_INFO`).
- **Rationale**: Windows shows it with the icon's name and it needs nothing else. GPUI's `show_system_notification` would write an application
  identity into the registry (read).
- Windows may hold it back, for example during a full-screen game. It is not shown a second time then.

## 7. New direct dependencies

| Package | Requirement | Why what is there is not enough |
|---|---|---|
| `raw-window-handle` 0.6 | FR-005: hide the window | GPUI gives the window's number only through a trait of this package, and does not pass the trait on |
| `embed-resource` 3, only for building | FR-001, FR-002: icons | An icon for the executable, its window and Windows' list of startup apps must be a resource inside the file. Cargo cannot do this by itself |

Both are already in `Cargo.lock` as parts of GPUI, so nothing new is downloaded. `embed-resource` needs Microsoft's resource compiler, which the
build already uses for GPUI.

## 8. The picture

- **Decision**: Three faders on a rounded blue tile; grey with a red cross in the corner while not connected. See
  [the proposal](./tray-icon-proposal.png), also in the real sizes on a dark and a light taskbar.
- **Rationale**: The tile has its own background, so one picture fits both taskbars. The cross changes the shape, not only the colour.
- The files hold 16, 20, 24, 32, 48 and 256 pixels.

## Not Tested Yet

Nothing was shown on the screen for this research, because windows and icons that appear can disturb the user. What needs it is in the plan
under [Risks to Test First](./plan.md#risks-to-test-first).

## Sources

- [Shell_NotifyIconW](https://learn.microsoft.com/en-us/windows/win32/api/shellapi/nf-shellapi-shell_notifyiconw),
  [Notifications and the Notification Area](https://learn.microsoft.com/en-us/windows/win32/shell/notification-area)
- [SetWindowPlacement](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwindowplacement)
- [Run and RunOnce registry keys](https://learn.microsoft.com/en-us/windows/win32/setupapi/run-and-runonce-registry-keys)
- About `StartupApproved`, not from Microsoft: [Hexacorn](https://www.hexacorn.com/blog/?p=5992),
  [Windows Incident Response](https://windowsir.blogspot.com/2022/07/startupapprovedrun-pt-ii.html)
