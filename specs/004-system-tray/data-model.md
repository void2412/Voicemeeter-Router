# Data Model: System Tray

Nothing here is a copy of Voicemeeter's or Windows' state, except "added", which only the application can know.

## Icon

| Field | Values | Rules |
|---|---|---|
| look | connected, not connected | Connected only while the application's connection to Voicemeeter is. Follows each change |
| tooltip | [Texts](./contracts/external-interfaces.md#texts) | Belongs to the look |
| added | yes, no | Yes only after Windows has accepted the icon. No again when the taskbar has restarted. While no: a new try every second |

## Window

```text
              ×, if the icon is added (and, since spec 005, `keep_in_tray` is on)
   ┌───────┐ ─────────────────────────► ┌────────┐ ◄── start with --hidden
   │ shown │                            │ hidden │
   └───────┘ ◄───────────────────────── └────────┘
       │      click on the icon, "Open",     │
       │      "Exit" with unsaved changes,   │
       │      30 s without an icon           │
       ▼                                     ▼
   "Exit"; × otherwise; a second start; signing out  ──►  ended
```

- Minimised counts as shown. A click on the icon opens a minimised window too.
- Going to hidden closes the small windows (properties, effects, devices). Pages, scrolling and unsaved changes stay.
- Hidden, the application reads no levels and draws nothing. Names, formats, the VAIO extension and running changes go on.
- "Exit" with unsaved changes ends the application only after "Save" or "Discard".

## Start with Windows

Read from Windows whenever the menu opens. Never stored by the application.

| `Run` names this executable with `--hidden` | Windows' note says off | Tick |
|---|---|---|
| yes | no, or there is no note | on |
| yes | yes | off |
| no, or another path | any | off |

- Ticking writes `Run` and deletes the note. Unticking deletes both.
- If Windows refuses, the tick stays as it was, and a notification says so.

## Settings

| `Settings` field | Type | Default | Rule |
|---|---|---|---|
| `tray_notice_shown` | true or false | false | Set to true, and saved, when the notification is handed to Windows |
