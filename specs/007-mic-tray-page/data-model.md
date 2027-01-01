# Data Model: Mic Tray Page

## Mic tray (`Settings.mics`, by number)

| Field | Type | Rule | At first |
|---|---|---|---|
| Number | 1 to 999 | The first free one that was not used since the application started, so that nothing meant for a deleted one reaches a new one. It never changes, so Windows also keeps the place of the icon. If none is left, adding is refused | - |
| `Mic.apply_to` | List of targets ([spec 006](../006-hotkeys-page/data-model.md#target)) | Each once. Empty: the mic tray is not complete | Empty |
| `Mic.live`, `Mic.muted` | Look | See below | Green, yellow |
| `Mic.overlay` | On or off | | On |
| `Mic.size` | Percent | 60 to 300 | 100 |
| `Mic.place` | Two whole numbers, or none | Pixels from the top left corner of the main screen; may be negative. None: top right of the main screen | None |
| `Mic.sounds` | On or off | | On |
| `Mic.live_sound`, `Mic.muted_sound` | File name, or none | Ends with `.wav`. None: the built-in tone | None |
| `Mic.output` | Id and name of a playback device, or none | None: as Windows' volume mixer says | None |
| `Mic.off` | Yes or no | Written only if yes | No |

- **Complete**: it has at least one target. Only complete ones that are not off have an icon, an overlay and sounds. Below, and for the names on the overlays, one that is off counts as not complete; only its stamp,
  the baseline of its sounds and the button Mute or Unmute of its window go on, with the notification if Voicemeeter does not carry that out. A Click, Mute or Unmute from its icon or menu that
  comes too late does nothing.
- A file name has no folder in it, and the file is in the folder `mic-trays`. A missing or damaged file is no error: the built-in tone, or the first colour, is used and the window
  says so.

## Stamp

Each mic tray has a stamp while the application runs. It is new after every change of its links and each time the connection to Voicemeeter is lost, and is not saved. What can mute carries the
stamp it was offered with; with another stamp it does nothing. So an "Unmute" in a menu, or a click that waits, from before a lost connection does nothing after it is back.

## Look

One of: a ready-made colour by its name, a colour of the user's own, a picture by its file name, which ends with `.png` ([contract](./contracts/external-interfaces.md#settingstoml)). Anything else, such as
a mistyped colour, is refused with the name of the entry.

## State

| State | When | Icon | Words |
|---|---|---|---|
| Unknown | Voicemeeter is not connected, or has not reported all targets yet | Question mark, grey | Unknown |
| Muted | Voicemeeter reports every target as muted | Look for muted, crossed out | Muted |
| Live | It reports at least one target as not muted | Look for live | Live |

A target is muted as with hotkeys: strip and bus by their mute, a cell when its strip is not sent to the bus.

## Changes (`Change`)

What icon, menu, overlay and window can ask for, always with the number of the mic tray. Click, Mute and Unmute also have the [stamp](#stamp) and are dropped if it is not the present one. A
change for a number that is gone does nothing, also if it comes from a dialog that was open meanwhile.

| Change | Does |
|---|---|
| Click | Has the state that the icon showed. If a wish of a Click of this mic tray is open (see [below](#a-wish)): the opposite of that wish. Otherwise: unmutes all targets if it showed muted, mutes all if it showed live. Nothing if it showed unknown, or while the state is unknown. What others have asked for does not count. Comes only from an icon that is [there](#what-is-shown-for-each-icon) |
| Mute, Unmute | Exactly that, for all targets. Nothing while unknown |
| Link | Adds or takes away one target |
| Off, on | "Exit" in the menu: off. The switches on the page and in the window: both |
| Overlay on, off | |
| Size | |
| Place | Also switches the overlay on, if it comes from "Bring overlay here" |
| Reset place | Back to none |
| Look | For live or muted: a colour, or a picture that has been copied |
| Ask for a colour, a picture, a sound | Opens Windows' dialog; then one of the changes above or below |
| Sounds on, off | |
| Sound | For live or muted: a file that has been copied, or the built-in one |
| Output | |
| Test | Plays the sound for live or muted |

Click, Mute and Unmute are decisions of the user: what "Push to mute" has muted and would open again on release forgets their targets, as with "Toggle mute".

All but Click, Mute, Unmute, the questions and Test change the settings with `Settings::change`. If that fails, nothing changes and the reason is shown.

## When a sound is played

For each complete mic tray with sounds on, `Shell` looks at every step:

| Before | Now | Sound |
|---|---|---|
| Live | Muted | Muted |
| Muted | Live | Live |
| No baseline | Anything | None |

- **Baseline**: the state that the next change is compared with. There is none after a start, after a lost connection and after a change of the links. It is taken, silently, at the first step at
  which the state is known and `Mixer` has nothing pending for the targets. So the mute that "Push to talk" makes when Voicemeeter connects belongs to the baseline, and every change after it is
  heard.
- Sounds switched on later do not play for what was before.
- Mic trays that change in the same step, with the same sound and the same output: once. In different steps each is heard.
- A sound ends the one before of the same mic tray, also if another mic tray shared it.

## Where an overlay may be

- The whole overlay is always on the screens. It may reach over the edge between two screens if both cover it.
- When the screens change: an overlay that is still partly on a screen moves to the nearest allowed place; otherwise it goes to the top right of the main screen.
  The saved place stays, so that it is back there when the screen is.
- Without a saved place: top right of the main screen, 24 units from the edges; the next one without a place below it.
- "Bring overlay here": in the middle of the screen with the mouse, 80 units from its top.
- A new size keeps the top left corner, if there is room.

## A wish

What the last Click, Mute or Unmute of a mic tray asked for, with its stamp. A new one replaces it. Only the wish of a Click turns the next Click around; that of Mute and Unmute is only kept for the
notification. It is open until one of these:

| Step | Then |
|---|---|
| Something is still pending in `Mixer` for a target | Wait |
| Nothing pending, all targets as wanted, and the icon shows it or is not there | It is over. Until then a second click would carry the old picture |
| Nothing pending, and Voicemeeter has not reported the wanted state since it was asked for | A notification, once. It is over |
| Voicemeeter has reported the wanted state, and then another one | It is over, without a notification |
| Something else has changed a target meanwhile (hotkey, page, another mic tray), the links have changed, or the connection is lost | It is over, without a notification |

`Mixer` counts for each target how often a change was asked for. The wish keeps the count after its own; another count means that something else has asked. This is looked at with each Click, not only in
the next step, and notices also a change that was changed back.

## What is shown, for each icon

| Event | Then |
|---|---|
| Windows has taken the icon or its change | It is there. That state counts as shown, and a Click carries it |
| Windows has refused a change | At once, in this order: it counts as not there, it is taken away, and it is added with the present state |
| Windows has refused to add it | It counts as not there and is tried again every second, with the state of that moment |
| Windows has added it and refused its version | It is taken away at once, and then as above |
| A message comes from an icon that is not there | Nothing is done |
| The taskbar has restarted | Every icon is added again, each with its own retries |
| Its mic tray is deleted, switched off, or has no links any more | It is taken away. If Windows refuses that, it counts as not there and this is tried again every second, until it succeeds or the taskbar has restarted |

All of this is also true for the application's own icon. Before this feature, a refused change and a refused version of it were ignored.

If Windows also refuses to take the icon away, the taskbar does not answer, and the old picture can stay until it does. A click on it then does nothing. Overlays, sounds, page and hotkeys go
on, because nothing of them runs on the thread that waits for the taskbar.

For an overlay: if Windows refuses a new picture, the overlay is hidden at once and tried again every second, with the state of that moment. It never stays with an old state.

Whether the application's own icon is there depends on that one alone ([spec 004](../004-system-tray/spec.md): the window opens by itself if it is missing).
