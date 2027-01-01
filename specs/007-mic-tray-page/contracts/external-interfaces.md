# Contract: Additions for the Mic Tray Page

The contracts of [spec 001](../../001-mixer-page/contracts/settings-and-log.md), [spec 004](../../004-system-tray/contracts/external-interfaces.md) and
[spec 006](../../006-hotkeys-page/contracts/external-interfaces.md) stay valid. For Voicemeeter nothing new is read or written.

## `settings.toml`

```toml
# mic-1 to mic-999
[mics.mic-1]
# As for hotkeys: strips, buses, and cells as strip/bus.
apply_to = ["strip-1"]
# green, yellow, white, cyan, lavender, red, a colour such as "#36ec97", or a picture in the folder mic-trays, ending with .png.
live = "green"
muted = "yellow"
overlay = true
# Percent, 60 to 300
size = 82
# Of the top left corner, in pixels. Missing: top right of the main screen.
place = [168, 0]
sounds = true
# In the folder mic-trays. Missing: the built-in tones.
live_sound = "sound-1.wav"
muted_sound = "sound-2.wav"
# Missing: as Windows' volume mixer says.
output = { id = "{0.0.0.00000000}.{...}", name = "Speakers" }
# Only there while it is switched off.
off = true
```

- Every entry may be missing and then has its first value from the [data model](../data-model.md#mic-tray-settingsmics-by-number). Without mic trays there is no `mics`.
- A wrong entry is named, such as `mics.mic-1: size 20 is not between 60 and 300`.
- Files from before still load. An older version of the application refuses a file with `mics`.

## Folder `mic-trays` beside `settings.toml`

| File | What |
|---|---|
| `picture-1.png`, `picture-2.png`, … | Chosen pictures, 64 by 64 pixels |
| `sound-1.wav`, `sound-2.wav`, … | Copies of chosen sounds |

Written only when the user chooses a file, under a name that no file there has. The application never overwrites or deletes a file in this folder; the user may delete those that no
entry names.

## Accepted files

| | Accepted |
|---|---|
| Picture | PNG, ICO, JPEG, BMP; up to 8192 by 8192 pixels and 50 MB |
| Sound | WAV; PCM with 8, 16, 24 or 32 bit or float with 32 bit; mono or stereo; 8000 to 192000 Hz; up to 60 seconds |

## The icon of a mic tray

| | |
|---|---|
| Pointing at it | *names* - Muted, *names* - Live, or *names* - Unknown, at most 127 characters; if it is longer, the names are cut and end with … |
| Left click | Mutes or unmutes, the opposite of what it shows |
| Right click, Menu key, Enter, Space; also Enter after pointing with the mouse | The menu |

Names as on the Hotkeys page: "Mic (Hardware In 1), Mic in Stream (B2)".

## Its menu

| Entry | Notes |
|---|---|
| *names* - *state* | Cannot be chosen |
| **Mute** or **Unmute** | Bold. Grey while unknown, then "Mute" |
| - | |
| Show overlay | Tick |
| Overlay size (82%) ▸ | 60%, 75%, 100% (default), 125%, 150%, 175%, 200%, 250%, 300%; a tick at the present one |
| Bring overlay here | |
| Reset overlay position | Grey while the overlay is off |
| - | |
| Live icon ▸ | Green (default), Yellow, White, Cyan, Lavender, Red, each with its symbol; -; Own colour…, Picture…; a tick at the present one |
| Muted icon ▸ | The same, with Yellow (default) |
| - | |
| Play sounds | Tick |
| Output of the sounds ▸ | Windows volume mixer; -; the playback devices; a tick at the present one. A chosen device that is missing: its name with "(not connected)" |
| Test sounds ▸ | Mute sound, Unmute sound |
| - | |
| Mic Tray page | Opens the window with that page |
| Start with Windows | Tick, as in the application's own menu |
| Exit | Switches this mic tray off. The application goes on |

Sound files are chosen in the window only; MicTray's menu has no entry for them either.

## The page

| Where | Text |
|---|---|
| Side bar, page title | Mic Tray |
| Below the title | Each has an icon beside the clock. A click on it mutes or unmutes. New icons may be behind the arrow there; drag them out to see them always. |
| Empty list | There are no mic trays yet. |
| Button | Add mic tray |
| A line | Icon, *names*, *state*, a switch, Edit, Delete. Switched off: no icon, and "Off" as the state |
| A line without links | Choose what it applies to |
| Failed change | It cannot be saved: *reason* |

## The window

Title: Mic Tray. From top to bottom:

| Part | Text |
|---|---|
| Heading | *names*, *state*, a switch "Use this mic tray", and a button Mute or Unmute. Without links: Not linked yet, Unknown, and Mute in grey |
| Links | Applies to; the grid of the Hotkeys page |
| Below the grid, with a cell | A cell can be live although its strip is muted. |
| Below the grid, nothing chosen | Choose what it applies to |
| Overlay | Show overlay (switch); Size (slider with the percentage); Bring overlay here, grey while it is switched off or has no links; Reset overlay position |
| Look | Live icon, Muted icon: the six colours as buttons with the symbol; Own colour…; Picture… |
| Sounds | Play sounds (switch); Output of the sounds; Mute sound, Unmute sound: the name "Built-in" or "Own file", Choose…, Built-in, Test |
| Missing output | *name* is not connected, so nothing is played. |
| Missing file | The file is missing, so the built-in one is used. |
| Damaged file | The file cannot be used, so the built-in one is used. |
| File not accepted | It cannot be used: *reason* |

## The overlay

| State | One mic tray with links that is not switched off | More than one, whether their overlays are on or off |
|---|---|---|
| Muted | Mic muted | *name* muted |
| Live | Mic live | *name* live |
| Unknown | Unknown | *name* unknown |

*name*: the name of the first target, or its position if it has none.

## Notification

*names*: Voicemeeter did not carry out the mute. — or: … the unmute. At most 255 characters; if it is longer, the names are cut and end with ….

## Log

- Mutes as every other write, such as `Strip[0].Mute: 1 → 0`.
- `mic trays: 1 → 2` when one is added or deleted.
- `mic tray 1: clicked`, or `… muted from its menu` and `… unmuted from its menu`, or `… muted in its window` and `… unmuted in its window`. Not for one that does nothing, such as a click while unknown.
- For each change of a state, whoever made it: `mic tray 1: is muted` (or `live`, `unknown`) at the step in which Voicemeeter reports it, `… icon shows muted` when Windows has taken the icon,
  `… overlay shows muted` when Windows has taken its picture, and `… plays muted` when the sound begins. SC-002 limits the time from the first of them to each other one.
- `mic tray 1: no icon yet: ` with the reason, once, and `mic tray 1: icon added` when it is there after that.
- `mic tray 1: no sound: ` with the reason.
