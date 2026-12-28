# Data Model: Mixer Page

Everything here except Settings is read from Voicemeeter or Windows and is never stored by the application.

## Mixer (read from Voicemeeter)

| Field | Type | Rule |
|---|---|---|
| `strips` | 8 Strips | Order fixed: Hardware In 1-5, Virtual In 1-3 |
| `buses` | 8 Buses | Order fixed: A1-A5, B1-B3 |
| `outputs` | list of Output devices | Read again when the device list is opened and once a second while it is open |

### Strip

| Field | Voicemeeter name | Rule |
|---|---|---|
| `name` | `Strip[i].Label` | May be empty; then the position is shown |
| `mute` | `Strip[i].Mute` | on or off |
| `sends[8]` | `Strip[i].A1` ... `Strip[i].B3` | on or off each |
| `levels[8]` | `Strip[i].GainLayer[j]` | -60 to +12 dB each |
| overall level | not read | Highest of `levels` |

### Bus

| Field | Voicemeeter name | Rule |
|---|---|---|
| `name` | `Bus[i].Label` | May be empty; then the position is shown |
| `mute` | `Bus[i].Mute` | on or off |
| `level` | `Bus[i].Gain` | -60 to +12 dB |
| `device` | `Bus[i].device.name` | A1-A5 only. Empty means none |

### Output device

`name` and `kind` (WDM or ASIO). ASIO is offered on A1 only.

A bus's device is **available** if its name is in Voicemeeter's list under any kind, else **unavailable**.

## Virtual device (read from Windows)

| Field | Rule |
|---|---|
| `pin` | 1-8 for playback (strips) or recording (buses); found by driver pin, never by name |
| `id` | Windows' id, used to open the device |
| `name` | Current name in Windows |
| `original name` | From the fixed table in the [contract](./contracts/external-interfaces.md) |

**Pin to strip or bus**: playback 1-5 → Strip 1-5, 6-8 → Strip 6-8; recording 1-5 → A1-A5, 6-8 → B1-B3.

**Wanted name**: the strip's or bus's name, or the original name if that is empty. If the wanted and current
names differ, the heading offers to apply it, unless the user chose to rename in Voicemeeter only.

## Pending change

What the user asked for and Voicemeeter has not confirmed yet. At most one for each parameter.

```text
(none) --user moves or clicks--> Moving --target written--> Waiting --reported value matches--> (none)
                                   ^                           |
                                   +------user moves again-----+--500 ms or error code--> error shown, (none)
```

- `target` is clamped to -60 to +12 dB when it is created.
- **Moving**: each 20 ms step brings a per-bus level at most 4.8 dB closer. A bus level changing by more than
  6 dB is sent once as `FadeTo`, and waiting then lasts for the fade plus 500 ms.
- A level matches if it is within 0.1 dB.
- Losing the connection removes all pending changes without writing them.

## Connection

| State | When | Page |
|---|---|---|
| Not installed | Voicemeeter's folder or DLL not found | Message; nothing is written |
| Disconnected | The change check reports no server | Message; checked again every 20 ms |
| Unsupported | Connected, but Standard or Banana | Message naming the edition; nothing is written |
| Connected | Potato | Grid |

Any state can follow any other while the application runs, except that "Not installed" needs a restart.

## Settings (stored)

| Field | Default | Rule |
|---|---|---|
| `words.strip` | `"Strip"` | Spaces around it removed; empty means default |
| `words.bus` | `"Bus"` | As above |
| `windows_rename` | `"ask"` | `"ask"`, `"both"` or `"voicemeeter-only"` |
