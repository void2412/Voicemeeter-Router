# Data Model: Hotkeys Page

## Hotkey (`Settings.hotkeys`, a list)

| Field | Type | Rule |
|---|---|---|
| `Hotkey.action` | `toggle-mute`, `push-to-mute`, `push-to-talk`, `open-mixer`, `open-audio-flow` | Required |
| `Hotkey.keys` | List of keys | 0 to 4, each once. Saved with Ctrl, Shift, Alt and Win first, then as pressed |
| `Hotkey.apply_to` | List of targets | Each once. Must be empty for the two actions that open a page; choosing one of these empties it |

- **Complete**: it has at least one key, and at least one target if its action mutes. Only complete hotkeys act and are watched for.
- An empty list is not written to the file. An unknown word, key or target is
  named with its line in the file, a broken rule of this table with the number of the hotkey in the list, from 1.

## Key

A key code of Windows with a fixed name, from [the contract](./contracts/external-interfaces.md#names-of-keys). Never the left or right mouse
button, Escape or Tab: these end the choosing. A file with one of them is refused.
Nor characters that a program "types" without a key.

## Target

| In the file | Means | Is muted when |
|---|---|---|
| `strip-1` to `strip-8` | The whole strip | `Strip[i].Mute` is on |
| `bus-1` (A1) to `bus-8` (B3) | The whole bus | `Bus[i].Mute` is on |
| `strip-1/bus-6` | The cell of strip 1 in B1 | It is not on, so also when it is empty |

## What is held (not saved)

| Field | Meaning |
|---|---|
| `State.held` | The chosen keys that are down |
| `State.active` | The hotkeys that have begun and are not released |
| `State.silenced` | Targets that "Push to mute" has muted and that come back |

**Begin**: when a key goes down that was not held, every complete hotkey begins that has this key, whose keys are all held, and whose keys are not
part of the longer combination of another hotkey whose keys are all held.

**End**: an active hotkey is released when one of its keys goes up, or when a longer combination that contains its keys begins.

**Let go**: it ends without a release that Windows has reported, see [below](#when-hotkeys-are-let-go).

## What a press and a release do

| Action | Begin | Release |
|---|---|---|
| Toggle mute | All targets muted → unmute all; otherwise mute all. They are taken out of `State.silenced` | - |
| Push to mute | Mute the targets that are not muted and note them in `State.silenced` | Unmute its targets in `State.silenced`, except those of rule 2 and 3. When it is let go: nothing, and they are no longer noted, except those of rule 2 |
| Push to talk | Unmute the targets | Mute the targets, except those of rule 1. Also when it is let go |
| Open a page | Bring the window to the front with it | - |

1. Another active "Push to talk" has the target: it stays open.
2. Another active "Push to mute" has the target: it stays muted and noted.
3. A "Push to talk" has the target and none of these is active: it stays muted, and is no longer noted.

## When hotkeys are let go

Letting go never unmutes anything. Except in the first row it concerns all active hotkeys, and their keys stay held until they really go up, so
that they begin nothing again. In the same way, a key that is down already when it becomes a chosen key does not count until it was released.

| When | Then also |
|---|---|
| Windows calls a held key "up" without having reported its release (locked, sleep, a program with more rights in front) | The key counts as up. Concerns the hotkeys with this key. If Windows reports it again while it is still held, it counts as a press; the application cannot tell the difference. So "Push to talk" opens again until it is released. Only "Toggle mute" does not unmute with such a key until its release was reported, because that could be the same hold. It still mutes |
| The list of hotkeys changes | Keys that are down count for no hotkey until they were released, also not for a new one. Targets of a complete "Push to talk" that were not targets of one before are muted. The others stay as they are |
| Keys are being chosen | Nothing acts until that ends |
| Voicemeeter is gone | Nothing is written, muted cells stay shown as muted, and the state is forgotten |
| The application ends | One more write to Voicemeeter |

**Connected** (at the start, or Voicemeeter comes back): all targets of complete "Push to talk" hotkeys are muted.

## Choosing keys (`Recorder`)

| Step | Rule |
|---|---|
| Begin | Keys that are down already do not count until they were released |
| Key down | Added, up to 4. Escape, Tab and the left and right mouse button are not added |
| First release of an added key | Finished with the keys so far |
| Escape, Tab, click elsewhere, other window, other page | Ended without a change |

## What a line says

Several can be shown at once.

| When | Text ([contract](./contracts/external-interfaces.md#texts)) |
|---|---|
| No keys | Choose keys |
| The action mutes, no targets | Choose what it applies to |
| Another hotkey has the same keys | Same keys as another hotkey |
| Only keys for writing: letters, digits, punctuation, Space, Enter, Backspace, number pad; also with Shift | Also acts while you write |

## Over programs that run as administrator (`Administrator`)

| State | How it is known | Switch |
|---|---|---|
| Not needed | The application itself has administrator rights, or Windows has user account control switched off | Not shown; a text says that it works already |
| Not possible | The user has no administrator rights | Cannot be changed; a text says why |
| Asking | Windows' permission window is open | Cannot be changed |
| Off | There is no task | Off |
| On, starting | The task was run, the second process has not reported within 10 seconds yet | On |
| On, works | It has reported with the same version | On |
| On, does not work | It has not reported, or has ended | On, with a text |
| On, outdated | It has reported with another version | On, with a text. Its reports are not used |

The first row that fits counts. While there is no hotkey, the task is not run, and the state stays "On, starting".

Nothing of this is in the settings file. The task is the only truth.
