# Research: Settings Window

Read in this repository and in the sources of `gpui-kit` 1.2.0 on 2027-01-01. Nothing was tried on the screen.

## 1. A window or a page

- **Decision**: A small window, like the properties.
- **Rationale**: The user calls it "settings window". Three switches do not fill a page, and the page behind it stays as it is, also with
  unsaved changes on the Sound Fx page.
- **Alternatives considered**: A page in the side bar: leaving the Sound Fx page would first ask about unsaved changes. A dialog over the
  main window: blocks the page behind it.

## 2. The switch

- **Finding**: `Switch` is used in the Fx windows and for hardware acceleration. It shows the value it is given and only reports a click, so
  after a failed change it shows the old state without extra code. It can be reached with Tab and has a name for screen readers.
- **Decision**: `Switch` everywhere, also instead of the one `Checkbox` in `properties.rs`.

## 3. Knowing about a change of "Start with Windows" from elsewhere

- **Finding**: It can be changed in the tray menu and in Windows' own list (Task Manager, Settings). `cx.observe_window_activation` reports
  when a window comes to the front. After the tray menu closes, no window of the application has to come to the front.
- **Decision**: Read when the window comes to the front, which covers Windows' own list, and send an event from the tray menu.
- **Alternatives considered**: Reading every second: polling, which the user has asked to avoid. Having Windows report changes of the
  registry key (`RegNotifyChangeKeyValue`): a thread more, for a list the user has to leave our window to change.

## 4. × that ends the application

- **Finding**: `Shell::may_close` already ends the application when there is no icon, and `quit_with` in `main.rs` quits when the main
  window is gone. "Exit" differs only in opening the window for a question.
- **Decision**: One function for both; see [plan.md](./plan.md#what--does).

## 5. The entry in the settings file

- **Decision**: `keep_in_tray`, true or false, true if missing. Always written, like `hardware_acceleration`, so that the file shows what can
  be set (constitution, Principle IV).
- **Consequence**: After the first saved change, an older version refuses the file. Leaving the entry out while it is true would delay
  that, but hide the setting from somebody who reads the file.

## 6. Applying hardware acceleration

- **Finding**: It is read once, before the first window, by the drawing library (spec 001, research "Hardware acceleration"). It cannot
  change while windows are open.
- **Decision**: Say how to apply it. No button that restarts; it is not asked for.

## 7. Testing "Start with Windows" from the window

- **Finding**: `Startup::at` already takes the registry key, and the test of `startup.rs` uses a key of its own that it deletes.
- **Decision**: The window is given a `Startup`. Its tests give it one on such a key, so no test touches Windows' real list. A key that is
  not allowed makes Windows refuse, for the test of a failed change.
