# Feature Specification: Settings Window

**Feature Branch**: `005-settings-window`

**Created**: 2027-01-01

**Status**: Draft

**Input**: User request of 2027-01-01: "ok, settings windows now put hardware acceleration switch in there as well. try to use switch
instead of tick box." It is item 4 in [docs/todo.md](../../docs/todo.md): "Settings window. Also shows 'Start with Windows' and what
the window's × does: hide in the tray or exit".

The *tray*, *hidden* and "Exit" are defined in [spec 004](../004-system-tray/spec.md); the main window in
[spec 001](../001-mixer-page/spec.md). A *switch* is the sliding on/off control that the Fx windows already use.

## Why

The settings of the application itself are scattered: hardware acceleration is a switch in the side bar, "Start with Windows" is only in
the tray menu, and what × does cannot be chosen at all. The features that follow (hotkeys, MicTray) bring more settings, which need a
place.

The text under the hardware acceleration switch, "Close and reopen the app to apply", has also become wrong: × hides the window now, so
closing and opening it applies nothing.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Find the Settings in One Place (Priority: P1)

The user clicks "Settings" in the side bar. A small window shows the settings of the application, each as a switch with a name and one
line that says what it does.

**Why this priority**: Everything else in this feature is shown there. Moving hardware acceleration and showing "Start with Windows"
already makes it useful.

**Independent Test**: Open the settings, switch "Start with Windows" on, open the tray menu and see the tick. Untick it there and see the
switch go off.

**Acceptance Scenarios**:

1. **Given** any page is shown, **When** the user clicks "Settings" at the bottom of the side bar, **Then** the settings window opens and the page stays as it is.
2. **Given** the settings window is open, **When** the user clicks "Settings" again, **Then** the same window comes to the front.
3. **Given** the settings window is open, **When** the user changes a switch, **Then** the choice is kept at once, without a "Save"
   button, and is still there after the next start.
4. **Given** "Start with Windows" was changed in the tray menu or in Windows' own list of startup apps, **When** the user
   comes back to the settings window, **Then** the switch shows what Windows will really do. A change in the tray menu is shown at once.
5. **Given** the user looks at the side bar, **When** they look for hardware acceleration, **Then** it is no longer there but in the
   settings window.

---

### User Story 2 - Choose What × Does (Priority: P1)

The user who does not want the application to stay in the tray switches "Keep running in the tray" off. From then on × ends it.

**Why this priority**: Today × always hides. The user asked for this choice on 2026-12-30.

**Independent Test**: Switch it off, click ×, and confirm that the icon and the application are gone. Start it, switch it on, click ×, and
confirm that the icon stays.

**Acceptance Scenarios**:

1. **Given** the user never changed it, **When** they click ×, **Then** the window is hidden, as today.
2. **Given** it is off, **When** the user clicks ×, **Then** the application ends in the same way as with "Exit", and the icon disappears.
3. **Given** it is off and there are unsaved changes on the Sound Fx page, **When** the user clicks ×, **Then** the application asks about
   them, as "Exit" does.
4. **Given** it is off, **When** the user minimises the window, **Then** it goes to the taskbar, as today.

---

### User Story 3 - Switch Hardware Acceleration (Priority: P2)

The user switches hardware acceleration on or off and is told how to make it take effect.

**Why this priority**: The switch works today. It moves, and its text becomes right again.

**Independent Test**: Switch it off, read the text, exit from the tray menu, start the application, and confirm that it is off and the
text is gone.

**Acceptance Scenarios**:

1. **Given** the switch shows what the running application uses, **When** the user changes it, **Then** a text beside it says that the
   application must be exited from the tray icon and started again.
2. **Given** that text is shown, **When** the user changes the switch back, **Then** the text disappears.

### Edge Cases

- The settings file cannot be written: a message says why, and the switch goes back to what is really kept.
- Windows refuses to change "Start with Windows": the same.
- The main window is hidden or closed while the settings window is open: the settings window closes with it, like the other small windows.
- There is no tray icon: × ends the application whatever is chosen, so that it can never run unseen (spec 004, FR-011).
- "Keep running in the tray" is off and "Start with Windows" is on: the application still starts hidden. A click on the icon opens the
  window, and × then ends the application.
- There is no tray icon and hardware acceleration was changed: the text still names "Exit" in the menu of the icon. × does the same then.
- Voicemeeter is not running: every setting can be changed, because none of them needs it.
- The first × shows the notification of spec 004 (FR-007) only when it really hides the window.

## Requirements *(mandatory)*

### Functional Requirements

**The window**

- **FR-001**: The side bar MUST have "Settings" where the switch for hardware acceleration was (user, 2027-01-01). It opens the settings
  window. There MUST be at most one; asking for it again MUST bring it to the front.
- **FR-002**: The window MUST show these settings:

  | Name | Off or on at first | What it does |
  |---|---|---|
  | Start with Windows | Off | Starts the application after signing in, with only the tray icon |
  | Keep running in the tray | On | × hides the window. When off, × ends the application |
  | Hardware acceleration | On | Draws with the graphics card instead of the processor |

- **FR-003**: Each setting MUST be a switch, with its name and one line about what it does.
- **FR-004**: A change MUST be kept at once. If it cannot be kept, the reason MUST be shown and the switch MUST show the old state.
- **FR-005**: The window MUST be usable with the keyboard alone and with a screen reader, and close on Escape.

**The settings**

- **FR-006**: "Start with Windows" MUST show what Windows will really do each time the settings window comes to the front, and follow a
  change in the tray menu within 1 second. The entry in the tray menu MUST stay.
- **FR-007**: With "Keep running in the tray" off, ×, Alt+F4 and "Close window" on the taskbar MUST do exactly what "Exit" does, with the
  question about unsaved changes.
- **FR-008**: "Keep running in the tray" MUST take effect at once and MUST be on for everybody who has not chosen, also with an existing
  settings file.
- **FR-009**: While the choice for hardware acceleration differs from what the application uses, the window MUST say how to apply it, in
  words that are right for both ways in which × can work.
- **FR-010**: Hardware acceleration MUST no longer be in the side bar.

**Switches instead of tick boxes**

- **FR-011**: The tick box "Keep all names in Windows the same as in Voicemeeter" in the properties of a strip or bus MUST become a switch
  too, with the same meaning. It is the only tick box in the application's windows.

**General**

- **FR-012**: Opening the window and changing a setting MUST NOT change anything in Voicemeeter.

### Not in This Feature

- Settings of hotkeys and MicTray (items 2, 3 and 5 of the to-do list). They get their own pages.
- The choice about names in Windows. It stays in the properties; the user was asked on 2027-01-01 and named hardware acceleration only.
- Own words for "Strip" and "Bus" (postponed, see `docs/todo.md`).
- A button that restarts the application.

### Key Entities

- **Keep running in the tray**: on or off, in the settings file. On when the file does not say anything.
- **Hardware acceleration**: on or off, in the settings file, as today.
- **Start with Windows**: kept by Windows and not by the application, as in spec 004.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: From any page, every setting is at most two clicks away: one for the window, one for the switch.
- **SC-002**: Each of the three settings is the same after the application was ended and started again.
- **SC-003**: After ×, with "Keep running in the tray" off, the icon and the application are gone within 2 seconds, under the conditions of
  spec 004, SC-005.
- **SC-004**: Somebody who has never chosen anything notices no difference in what × does.
- **SC-005**: No tick box is left in the application's windows.

## Assumptions

- It is a small window of its own, like the properties, because the user calls it "settings window". It is not a page beside the mixer.
- The tray menu is drawn by Windows and has no switches. "Start with Windows" keeps its tick there.
- An older version of the application refuses a settings file with an entry it does not know. That is so for every new entry
  (constitution, Principle IV), and is said in the pull request.
