# Contract: Additions for the Settings Window

The contracts of [spec 001](../../001-mixer-page/contracts/settings-and-log.md) and
[spec 004](../../004-system-tray/contracts/external-interfaces.md) stay valid. Nothing is added for Voicemeeter, the command line or the registry.

## `settings.toml`

```toml
keep_in_tray = true   # × hides the window. false: × ends the application
```

Files from before still load and behave as before. An older version of the application refuses a file with this entry.

## Texts

| Where | Text |
|---|---|
| Button in the side bar, title of the window | Settings |
| Switch | Start with Windows |
| Its line | Starts after you sign in, with only the tray icon. |
| Switch | Keep running in the tray |
| Its line | The window's × hides it. When off, × exits the app. |
| Switch | Hardware acceleration |
| Its line | Draws with the graphics card instead of the processor. |
| Below it, while it is not applied | To apply it, choose Exit in the menu of the tray icon and start the app again. |
| After a failed change | It cannot be changed: *reason* |

The tray menu and the switch in the properties, "Keep all names in Windows the same as in Voicemeeter", keep their texts.

## Log

- `keep running in the tray: on → off` and `hardware acceleration: on → off`.
- `start with Windows: off → on` as in spec 004, also from the window.
- `exit with ×` when × is to end the application, before a question about unsaved changes; `exit from the tray` stays for "Exit".
