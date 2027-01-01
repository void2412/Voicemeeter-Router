# Feature Specification: System Tray

**Feature Branch**: `004-system-tray`

**Created**: 2026-12-31

**Status**: Draft. The user answered the three open questions on 2026-12-30, see [Decisions](#decisions)

**Input**: User request of 2026-12-30: "before continue, add todo with high priority (only under sound Fx page): 1. add
system tray support [...]". It is item 1 in [docs/todo.md](../../docs/todo.md), which also asks: "What closing the window
does once there is a tray icon: close the application or keep it in the tray?"

The *tray* is the row of small icons beside the Windows clock, including the ones behind its arrow. *Hidden* means that the
application runs without a window. Terms for Voicemeeter are defined in [docs/terminology.md](../../docs/terminology.md); the
window is defined in [spec 001](../001-mixer-page/spec.md).

## Why

The application does work that does not need its window: it gives Windows devices the names used in Voicemeeter, sets their
format again after a change, and keeps the VAIO extension switched on. Today that work stops when the window is closed, so
the window has to stay on the taskbar. The features that follow (MicTray, hotkeys) also need an application that runs without
a window.

## Decisions

The user chose on 2026-12-30:

| Question | Answer |
|---|---|
| What does the window's × do? | It hides the window; the application keeps running (FR-005) |
| What is in the right-click menu? | Open, "Start with Windows" and Exit. Muting comes with MicTray (FR-008) |
| Can the application start with Windows? | Yes, as a tick in the menu, off at first, starting hidden (FR-012) |

They added: "but these should be in the settings page later as well". So the settings window (item 4 of the to-do list) gets what ×
does and "Start with Windows" when it is built. Until then × always hides. Built since: [spec 005](../005-settings-window/spec.md).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Bring the Window Back From the Tray (Priority: P1)

The user sees the application's icon beside the clock and clicks it to get the window, wherever the window is.

**Why this priority**: Without a way back, the window must never be hidden. Everything else depends on this.

**Independent Test**: Start the application, put another window over it, click the icon, then minimise it and click again.

**Acceptance Scenarios**:

1. **Given** the application runs, **When** the user looks at the tray, **Then** there is exactly one icon for it, and
   pointing at it shows the application's name.
2. **Given** the window is behind other windows, minimised or hidden, **When** the user clicks the icon, **Then** the window
   is in front, with the size, place and page it had.
3. **Given** the window is already in front, **When** the user clicks or double-clicks the icon, **Then** it stays in front.
4. **Given** the application runs, **When** the user right-clicks the icon, **Then** a menu opens beside it with "Open" in
   bold, "Start with Windows" and "Exit".

---

### User Story 2 - Close the Window, Keep It Running (Priority: P1)

The user closes the window to clear the screen. The application keeps doing its work. "Exit" in the tray menu ends it.

**Why this priority**: This is the reason for having a tray icon.

**Independent Test**: Close the window, rename a strip in Voicemeeter, and confirm that the Windows device gets the name.
Then choose "Exit" and confirm that the icon and the application are gone.

**Acceptance Scenarios**:

1. **Given** the window is open, **When** the user clicks ×, **Then** the window and its taskbar button disappear, the icon
   stays, and nothing changes in Voicemeeter or Windows.
2. **Given** the window was closed for the first time ever, **When** it disappears, **Then** one Windows notification says
   that the application is still running in the tray and how to exit it. It is not shown again.
3. **Given** the application is hidden, **When** a strip is renamed in Voicemeeter, **Then** its Windows device gets the same
   name as quickly as with the window open.
4. **Given** the application is hidden or open, **When** the user chooses "Exit", **Then** it ends completely, as × does
   today, and the icon disappears.
5. **Given** the application is hidden, **When** something changes in Voicemeeter and the user opens the window, **Then** the
   window shows the current state.

---

### User Story 3 - See Whether Voicemeeter Is Connected (Priority: P2)

The user can tell from the icon whether the application is connected to Voicemeeter, without opening the window.

**Why this priority**: A hidden application that has lost Voicemeeter would otherwise look as if it were working.

**Independent Test**: Hide the window, close Voicemeeter, look at the icon, start Voicemeeter again.

**Acceptance Scenarios**:

1. **Given** the application is connected, **When** Voicemeeter closes, **Then** the icon changes to its "not connected" look
   and pointing at it says "Voicemeeter is not running".
2. **Given** the icon shows "not connected", **When** Voicemeeter runs again, **Then** the icon changes back by itself.

---

### User Story 4 - Start With Windows (Priority: P3)

The user ticks "Start with Windows" in the tray menu. From then on the application is in the tray after signing in.

**Why this priority**: Useful once the application runs hidden, but it can be started by hand.

**Independent Test**: Tick it, sign out and in, and confirm that the icon is there and no window opened. Untick it and repeat.

**Acceptance Scenarios**:

1. **Given** it is ticked, **When** the user signs in to Windows, **Then** the application starts hidden.
2. **Given** it is ticked and the application was started by Windows, **When** Voicemeeter starts later, **Then** the
   application connects by itself.
3. **Given** the application was never told to, **When** the user signs in, **Then** it does not start.

### Edge Cases

- Windows puts new tray icons behind the arrow beside the clock. An application cannot change that; the user can drag the icon
  out. The notification of FR-007 says where to look.
- The Windows taskbar restarts (after a crash or an update): the icon comes back by itself.
- The application is started again while one is hidden: as today, the new one closes the old one. Its window opens, and only
  one icon is left.
- The settings file has an error: the window with the problem opens as today. There is no tray icon then, and × ends the
  application, because there is nothing to keep running.
- The icon cannot be created: this is logged, and × ends the application as today, so that it can never run unseen. If it is
  hidden and there is no icon for 30 seconds, its window opens.
- Properties, effects or other small windows are open when the main window is closed: they close with it, as today.
- The window was on a screen that is no longer connected: it opens on a screen that is.
- The application has a question for the user while it is hidden, such as the one before the first rename in Windows (spec 001,
  FR-019): the question waits until the window is opened, and the rename waits with it, as today. No window opens by itself.
- Windows refuses a name or format while the application is hidden: as when minimised, the message may be gone when the window is
  opened, but the log keeps the error. The warning at the start that Voicemeeter uses other VAIO buffers waits after a hidden start
  until the window is opened, because only the user can act on it.
- There are unsaved changes on the Sound Fx page: × hides the window without a question, because nothing is lost, and what is heard stays
  as it is. "Exit" opens the window and asks whether to save, as closing does today (spec 003).
- Windows shuts down or the user signs out while the application is hidden: it ends without a question.
- "Exit" is chosen while Voicemeeter is being restarted for a new buffer size: the application finishes that first, as today.

## Requirements *(mandatory)*

### Functional Requirements

**The icon**

- **FR-001**: While the application runs, it MUST have exactly one icon of its own in the tray, beside one for each mic tray in use
  ([spec 007](../007-mic-tray-page/spec.md)). The icon MUST disappear when the
  application ends normally, and MUST come back by itself when the Windows taskbar restarts.
- **FR-002**: This icon MUST have a different look while Voicemeeter is not connected. Both looks MUST be recognisable on a
  light and on a dark taskbar and differ in shape, not only in colour.
- **FR-003**: Pointing at the icon MUST show the application's name and, while not connected, why: Voicemeeter is not running, or it cannot be
  connected to.
- **FR-004**: A click on the icon MUST show the window in front of others, with the page, size and place it last had.

**Closing and exiting**

- **FR-005**: Closing the window MUST hide it and keep the application running. This applies to ×, Alt+F4 and "Close window"
  on the taskbar. Since [spec 005](../005-settings-window/spec.md), the user can choose that it ends the application instead.
- **FR-006**: While hidden, the application MUST keep doing everything it does without the user's action: names, formats and
  the VAIO extension. It MUST NOT draw, or read levels that nothing shows.
- **FR-007**: The first time the window is hidden, one notification MUST say that the application still runs in the tray and
  how to exit it. That it was shown MUST be remembered in the settings file.
- **FR-008**: A right-click on the icon MUST open a menu with "Open", "Start with Windows" and "Exit".
- **FR-009**: "Exit" MUST end the application in the same way as closing the window does today, with the question about unsaved
  changes.
- **FR-010**: Hiding, showing and exiting MUST NOT change anything in Voicemeeter or Windows.
- **FR-011**: If there is no tray icon, closing the window MUST end the application. If the icon is missing for 30 seconds while it is
  hidden, the window MUST open.

**Starting with Windows**

- **FR-012**: The menu MUST have "Start with Windows", off until the user ticks it. When started that way, the application
  MUST start hidden.
- **FR-013**: The tick MUST show what Windows will really do, also if the user changed it in Windows' own list of startup apps.

**General**

- **FR-014**: The menu MUST be usable with the keyboard, and close on Escape or on a click elsewhere.
- **FR-015**: Minimising MUST work as today: the window goes to the taskbar.

### Not in This Feature

- Tray icons for microphones, their overlay and sounds (MicTray, items 2 and 5 of the to-do list).
- Hotkeys (item 3).
- The settings window (item 4), and with it a choice of what × does. Built in [spec 005](../005-settings-window/spec.md).

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: From a hidden application to a usable window takes one click and less than 1 second.
- **SC-002**: Hiding and opening the window 20 times leaves one icon, one running application and the same state in Voicemeeter.
- **SC-003**: Hidden, the application uses no more processor time than it does minimised.
- **SC-004**: The icon shows a lost or returned connection within 5 seconds.
- **SC-005**: After "Exit", the icon and the application are gone within 2 seconds, unless Voicemeeter is being restarted, an
  effect is being changed, or there are unsaved changes.

## Assumptions

- The application has no icon of its own yet. A simple one is drawn for this feature and shown to the user before it is used:
  [proposal](./tray-icon-proposal.png). The user got it on 2026-12-31 and has not objected. Another picture only replaces two files.
- "Start with Windows" is for the signed-in user only and needs no administrator rights. Windows itself keeps that setting,
  so it is not a hidden setting of the application (constitution, Principle IV).
- MicTray, the user's own program, has been replaced by [spec 007](../007-mic-tray-page/spec.md) and no longer runs beside the application.
