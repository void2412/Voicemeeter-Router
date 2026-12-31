# Data Model: Settings Window

## Settings

| Field | Type | Default | Rule |
|---|---|---|---|
| `Settings.keep_in_tray` | true or false | true, also when missing | Read at every ×. Saved at once |
| `Settings.hardware_acceleration` | true or false | true | As before: read once, at the start |

"Start with Windows" is not a field. Windows keeps it, by the rules in
[spec 004](../004-system-tray/data-model.md#start-with-windows).

## What × does

Also Alt+F4 and "Close window" on the taskbar.

| Icon in the tray | `Settings.keep_in_tray` | Unsaved changes on the Sound Fx page | Result |
|---|---|---|---|
| yes | true | any | Hidden, without a question |
| yes | false | no | Ended |
| yes | false | yes | The window comes to the front and asks. "Save" and "Discard" end it, "Cancel" does not |
| no | any | no | Ended |
| no | any | yes | As above |

An effect change that has begun is finished before the end, as with "Exit" today.

## Settings window (`SettingsWindow`)

| Field | Values | Rules |
|---|---|---|
| `SettingsWindow.startup` | on, off | What Windows said last. Read when the window opens or comes to the front, after a change in it, and after one in the tray menu |
| `SettingsWindow.running` | with or without the graphics card | What this run draws with. Differs from `Settings.hardware_acceleration` → the text about applying it is shown |
| `SettingsWindow.error` | none or a text | The last change that failed. Gone with the next one that works |

- At most one window. It closes with the main window, also when that is only hidden.
