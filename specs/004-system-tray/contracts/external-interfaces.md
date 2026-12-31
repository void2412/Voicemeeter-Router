# Contract: Additions for the System Tray

The contracts of the Mixer page ([Voicemeeter and Windows](../../001-mixer-page/contracts/external-interfaces.md),
[settings and log](../../001-mixer-page/contracts/settings-and-log.md)) stay valid. Nothing is added for Voicemeeter.

## Command line

| Call | Effect |
|---|---|
| `voicemeeter-router.exe` | As today: closes a running one and opens its window |
| `voicemeeter-router.exe --hidden` | The same, but in the tray only. Used by "Start with Windows" |

## Windows registry, `HKEY_CURRENT_USER`

| Key below `Software\Microsoft\Windows\CurrentVersion` | Value `Voicemeeter Router` | Use |
|---|---|---|
| `Run` | Text: `"<path of the executable>" --hidden` | Read; written and deleted only by "Start with Windows" |
| `Explorer\StartupApproved\Run` | 12 bytes, not described by Microsoft; the first is 03 when the user switched it off | Read; deleted only by "Start with Windows". Never written |

Values of other programs are never read or changed.

## `settings.toml`

```toml
tray_notice_shown = true   # The notification that the application is still running was shown
```

Files from before still load. An older version of the application refuses a file with this entry.

## Texts

| Where | Text |
|---|---|
| Tooltip, connected | Voicemeeter Router |
| Tooltip, Voicemeeter not running | Voicemeeter Router - Voicemeeter is not running |
| Tooltip, other reasons (not installed, refused, another edition) | Voicemeeter Router - not connected to Voicemeeter |
| Menu | **Open**, Start with Windows (tick), a line, Exit |
| Notification, once | Voicemeeter Router is still running. Its icon is beside the clock, maybe behind the arrow. To end it, right-click the icon and choose Exit. |
| Notification, if refused | "Start with Windows" could not be changed: *reason* |

## Log

- `hidden in the tray`, `opened from the tray`, `exit from the tray`, `started hidden`.
- `start with Windows: off → on`, and the reason if it failed.
- `no tray icon for 30 seconds, so the window opens`.
- `no tray icon yet: <reason>` once, and `tray icon added` when it worked after that.
