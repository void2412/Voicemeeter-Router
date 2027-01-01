# Contract: Additions for the Hotkeys Page

The contracts of [spec 001](../../001-mixer-page/contracts/settings-and-log.md) and
[spec 004](../../004-system-tray/contracts/external-interfaces.md) stay valid. For Voicemeeter nothing new is read or written.

## `settings.toml`

```toml
# Actions: toggle-mute, push-to-mute, push-to-talk, open-mixer, open-audio-flow.
[[hotkeys]]
action = "push-to-talk"
keys = ["Ctrl", "M"]
# Strips, buses, and cells as strip/bus: strip 1 only in B1 (bus 6).
apply_to = ["strip-2", "strip-1/bus-6"]

[[hotkeys]]
action = "open-mixer"
keys = ["F13"]
```

- `keys` and `apply_to` may be missing; the hotkey does nothing then. Rules: [data-model.md](../data-model.md#hotkey-settingshotkeys-a-list).
- Files from before still load. An older version of the application refuses a file with `hotkeys`.

### Names of keys

| Keys | Names |
|---|---|
| Letters, digits | `A` to `Z`, `0` to `9` |
| Function keys | `F1` to `F24` |
| Modifiers | `Ctrl`, `Shift`, `Alt`, `Win` |
| Number pad | `Num 0` to `Num 9`, `Num +`, `Num -`, `Num *`, `Num /`, `Num .` |
| Others | `Space`, `Enter`, `Backspace`, `Insert`, `Delete`, `Home`, `End`, `Page Up`, `Page Down`, `Up`, `Down`, `Left`, `Right`, `Caps Lock`, `Num Lock`, `Scroll Lock`, `Print Screen`, `Pause`, `Menu` |
| Mouse | `Middle mouse`, `Mouse 4`, `Mouse 5` |
| All others | `Key` and the number Windows has for it, such as `Key 186` |

Capital and small letters count as the same when the file is read.

## Command line

| Argument | Used by | Does |
|---|---|---|
| `--allow-keys` | The switch, with administrator rights | Makes the copy and the task. Exit code 0, or Windows' error |
| `--forbid-keys` | The switch, with administrator rights | Ends the second process, deletes the task and the copy. Exit code as above |
| `--watch-keys` | The task | Watches keys for the running application, and ends with it |

The copy in the folder for programs accepts only `--watch-keys` and ends at once otherwise. The argument has to be the only one and exactly like this. With one of them, the application does nothing else: it reads no settings, opens no window, and does not close a running application.

## In Windows, while the switch is on

| What | Where | Rights |
|---|---|---|
| Copy of the executable | `Voicemeeter Router keys\voicemeeter-router-keys.exe` in Windows' folder for programs | As that folder: users may read and run it |
| Task `Voicemeeter Router keys` | Task Scheduler, main folder | It belongs to the administrators. Administrators and the system: everything. The user: read and run. Nobody else: nothing. Highest rights, only on demand, several at once, also on battery, without a time limit, with the normal priority of programs |

The names of the task and of the folder belong to this switch alone: a task of this name and the copy are replaced and removed, whoever made them.
Anything else in the folder makes both jobs fail. A failed removal leaves the task, so that the switch stays on.

## Between the two processes

One message of Windows with the registered name `VoicemeeterRouterKeys`, between their two windows that are never shown:

| Direction | First number | Second number |
|---|---|---|
| Second process → application | Its window | Its version, from 1000 |
| Application → second process | A key code | 1: belongs to the next list |
| Application → second process | 0 | 0: the list is complete. Watch exactly the keys sent since the last 0 |
| Second process → application | A key code | 1: down, 0: up, 2: up as a guess ([data-model.md](../data-model.md#when-hotkeys-are-let-go)) |

The list changes at once, so that a key which stays in it can be held meanwhile and its release is still reported. A list without keys ends the watching.

So that both sides know the same, the second process also reports "up as a guess" for each key of a new list that is up, and when a key is up that was held
before it was chosen. While a key is held, it repeats "down" every 100 ms; that is no new press. If a message cannot be delivered, it ends.

The second process accepts nothing else from a program without administrator rights. The application uses the second process only if its window belongs to
the copy in the folder for programs, and ignores reports of keys it has not asked for. The version changes when this table does.

## Texts

| Where | Text |
|---|---|
| Side bar, page title | Hotkeys |
| Below the title | Hotkeys act in every program, also while this window is hidden. |
| Empty list | There are no hotkeys yet. |
| Button | Add hotkey |
| Actions | Toggle mute, Push to mute, Push to talk, Open Mixer page, Open Audio Flow page |
| Keys, none | Choose keys |
| Keys, while choosing | Press keys… (Esc: cancel) |
| Applies to, none | Choose what it applies to |
| Applies to | The names, such as "Mic (Hardware In 1), Mic in Stream (B2)". If another strip or bus has the name of the strip: "Mic (Hardware In 1) in Stream (B2)" |
| Button at the end of a line | Delete |
| Push to talk, when targets are chosen | Muted from now on, except while you hold the keys. |
| Notes | Same keys as another hotkey. · Also acts while you write. |
| Failed change | It cannot be saved: *reason* |
| Switch | Also over programs that run as administrator |
| Its line, off | Off: hotkeys do not act while such a program is in front. Windows asks for your permission. |
| Its line, on | Only a small part that watches the keys has administrator rights. Other programs of yours could ask it for keys, too. |
| Not needed | Hotkeys also act over programs that run as administrator. |
| Not possible | Hotkeys do not act while a program that runs as administrator is in front. Your Windows account cannot allow it. |
| Asking | Waiting for your permission… |
| Not allowed | You did not allow it. |
| Does not work | The part with administrator rights does not run. Hotkeys do not act over such programs. Switch it off and on again. |
| Outdated | The part with administrator rights is from another version. Switch it off and on again. |

## Log

- Mutes as every other write, such as `Strip[0].Mute: 1 → 0`.
- `hotkeys: 2 → 3` when one is added or deleted, never keys.
- `keys over administrator programs: off → on`, or with `failed` and the reason.
- `the part with administrator rights has started`, and `… has ended`.
