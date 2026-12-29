# Data Model: Mixer Page

Everything here except Settings is read from Voicemeeter or Windows and is never stored by the application.

## Mixer (read from Voicemeeter)

| Field | Type | Rule |
|---|---|---|
| `strips` | 8 Strips | Order in Voicemeeter fixed: Hardware In 1-5, Virtual In 1-3. Shown in the order of `order.strips` in the settings |
| `buses` | 8 Buses | Order in Voicemeeter fixed: A1-A5, B1-B3. Shown in the order of `order.buses` in the settings |
| `outputs` | list of Output devices | Read in the background at start, and 200 ms after Windows reports a changed audio device |

### Strip

| Field | Voicemeeter name | Rule |
|---|---|---|
| `name` | `Strip[i].Label` | May be empty; then the position is shown |
| `mute` | `Strip[i].Mute` | on or off |
| `sends[8]` | `Strip[i].A1` ... `Strip[i].B3` | on or off each |
| muted cells | not read | Sends that are off and shown as muted. Kept until the application closes; a send that is on is never muted |
| `levels[8]` | `faders.cells[i]` in the settings | -60 to +12 dB each. `Strip[i].GainLayer[j]` is `level` + `levels[j]`, see plan, Levels |
| `level` | `faders.strips[i]` in the settings | -60 to +12 dB. The strip's own fader |

### Bus

| Field | Voicemeeter name | Rule |
|---|---|---|
| `name` | `Bus[i].Label` | May be empty; then the position is shown |
| `mute` | `Bus[i].Mute` | on or off |
| `level` | `Bus[i].Gain` | -60 to +12 dB |
| `device` | `Bus[i].device.name`, `Bus[i].device.type` | A1-A5 only. An empty name means none |

### ASIO patch

`patch.asio[0-9]`: the ASIO input, from 1, for left and right of Hardware In 1-5; 0 for none. The user can choose 1
and 2; a higher one chosen in Voicemeeter is shown. Voicemeeter does not report how many inputs the device has.

### Output device

`name` and `kind` (WDM, ASIO, MME or KS).

**Offered** to the user: WDM, KS and MME on A1-A5, and ASIO on A1 only, except Voicemeeter's own ASIO devices.

A bus's device is **available** if its name is in Voicemeeter's list under any kind, else **unavailable**.

## Virtual device (read from Windows)

| Field | Rule |
|---|---|
| `pin` | 1-8 for playback (strips) or recording (buses); found by driver pin, never by name |
| `id` | Windows' id, used to open the device |
| `name` | Current name in Windows. Read together with `Mixer.outputs` |
| `original name` | From the fixed table in the [contract](./contracts/external-interfaces.md) |

**Pin to strip or bus**: playback 1-5 → Strip 1-5, 6-8 → Strip 6-8; recording 1-5 → A1-A5, 6-8 → B1-B3.

**Wanted name**: the strip's or bus's name, or the original name if that is empty. If the wanted and current
names differ for a second, Windows gets the wanted one.

**Writing to Windows**: only if the wanted and current names differ, only with `windows_rename` = `"both"`, and only
while Voicemeeter is connected. `"ask"` becomes `"both"` when the user renames with the checkbox left on. Each
combination of old and wanted name is tried once.

## Pending change

What the user asked for and Voicemeeter has not confirmed yet. At most one for each parameter.

```text
(none) --user moves or clicks--> Moving --target written--> Waiting --reported value matches--> (none)
                                   ^                           |
                                   +------user moves again-----+--time limit or error code--> error shown, (none)
```

- `target` is what the user asked for. A level is clamped to -60 to +12 dB when the target is created.
- The control shows `target` as long as the change is pending, and the reported value otherwise.
- The size of a change is measured from the last value written for it, or from the reported value if nothing has
  been written yet.
- **Moving**, per-bus level: each 20 ms step brings it at most 4.8 dB closer.
- **Moving**, bus level: a change of more than 6 dB is sent once as `FadeTo` with 300 ms. For those 300 ms,
  every new target is also sent as `FadeTo`, whatever its size, and the 300 ms start again.

| Written | Matches when | Time limit |
|---|---|---|
| Send, mute, ASIO patch | Equal | 500 ms |
| Level | Within 0.1 dB | 500 ms, after the end of a fade |
| Name | Equal, or the beginning of the written name, because Voicemeeter may shorten it. An empty result only matches an empty name. A result that equals the old name only matches at the time limit, because it may be out of date | 500 ms |
| Output device | Same device name and kind, or an empty name for none | 5 seconds, because Voicemeeter must open the device |

- When a time limit passes for the first time, the application logs in to Voicemeeter again and writes every pending
  change once more, starting from the reported value. Only the second time is an error.
- Losing the connection removes all pending changes without writing them.

## Connection

| State | When | Page |
|---|---|---|
| Not installed | Voicemeeter's folder or DLL not found | Message; nothing is written |
| Cannot connect | Login fails, for example because 4 programs are already connected | Message with the reason; nothing is written |
| Disconnected | The change check returns a negative number, or reading a value fails | Message; checked again every 20 ms |
| Unsupported | Connected, but Standard or Banana | Message naming the edition; nothing is written |
| Connected | Potato | Grid |

"Not installed" and "Cannot connect" are decided at start and need a restart of the application, because login may
happen only once. The other states can follow each other at any time.

## Source (read from Windows)

One line under an open strip: its input device or an application.

| Field | Meaning |
|---|---|
| Title | The name of the device, or the application's own description |
| Program | The file name of the application in small letters, which identifies it; none for an input device |
| Volume | 0 to 100% and mute, as Windows has them; or a note: "Waiting", "Not playing", "No volume", "Unavailable" |

An application the user added is stored with its title, its strip (1 to 8), whether it still waits to be moved, and its file.
See [the settings file](./contracts/settings-and-log.md).

## Settings (stored)

| Field | Default | Rule |
|---|---|---|
| `words.strip` | `"Strip"` | Spaces around it removed; empty means default |
| `words.bus` | `"Bus"` | As above |
| `windows_rename` | `"ask"` | `"ask"`, `"both"` or `"voicemeeter-only"` |
