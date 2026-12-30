# Data Model: Audio Flow Page

Items and lines are worked out from the state of Voicemeeter and Windows each time the page is drawn. Only what is under
"Settings" is stored. Strip, Bus, Output device, Source and Pending change are those of
[the Mixer page](../001-mixer-page/data-model.md).

## Item

One box in one of the four sections.

| Section | Item | Identified by | Shown when |
|---|---|---|---|
| 1 | Input device | name and kind | a strip uses it, or it is in `inputs` |
| 1 | ASIO input | number, from 1 | a strip uses it while A1 uses ASIO, or it is in `inputs`. "Unavailable" while A1 uses no ASIO |
| 1 | Application | file name in small letters | it has a session in Windows, or it is in `applications` |
| 2 | Strip | 0-7 | always, in the order of `order.strips` |
| 3 | Bus | 0-7 | always, in the order of `order.buses` |
| 4 | Output device | name and kind | a bus uses it, or it is in `outputs` |

System sounds are an application that cannot be moved. "Microphone" below means any input device.
Voicemeeter's own outputs are input devices only while a strip uses one; they are never offered (FR-003).

| Field | Rule |
|---|---|
| Title, icon | As on the Mixer page |
| Position, bit depth and sample rate, Fx | Strips and buses only, as on the Mixer page |
| Output device | A1-A5 only. Opens the window for choosing it |
| Moving bar | As on the Mixer page. Output device: its peak in Windows, which is measured before the volume. ASIO input, ASIO and KS device: none |
| Volume and mute | See below; or a reason why there is none |
| Note | "Not playing", "Waiting", "Unavailable" or "Missing". Missing: not running, and its saved file is no longer there |
| Take off | A small × on applications in `applications` and on every device. If strips or buses use the device, it is cleared there, as when the line is removed. The × says so first |

### Volume

| Item | Belongs to | Range |
|---|---|---|
| Application | All its sessions in Windows. The loudest is shown; muted if all are. A change applies to all | 0-100% |
| Microphone, output device (WDM, MME) | The device in Windows | 0-100% |
| Strip, bus | `level` and `mute` of the Mixer page | -60 to +12 dB |
| ASIO input, ASIO or KS device, application without a session | None: unavailable, with the reason. The same on the Mixer page | |

Unmuting writes only the mute, so the volume is the one before (FR-029).

## Line

From one item to one item in the next section.

| Field | Rule |
|---|---|
| From, to | Two items |
| Waiting | An application that has not opened an audio device since it was dropped. Drawn dashed |
| Stands out | The item under the mouse or with the focus is reached by going only right or only left along lines |
| Carries sound | Above -60 dB within the last 0.3 seconds, after the mutes in front of it ([research](./research.md#3-whether-a-line-carries-sound)). Never while waiting |

## Dropping an item

| From → to | Possible | Replaces | Written |
|---|---|---|---|
| Application → strip | The strip has a device in Windows; not system sounds | Its route to another strip | Device of the application in Windows; or waiting. Saved in `applications`, as on the Mixer page |
| Microphone → Hardware In 1-5 | It is available | The strip's input device or ASIO inputs | `Strip[i].device.wdm`, `.mme` or `.ks` |
| ASIO input → Hardware In 1-5 | A1 uses ASIO | The strip's input device or ASIO inputs | `patch.asio` left and right; an input device is cleared first |
| Microphone, ASIO input → Virtual In 1-3 | No: "takes applications only" | | |
| Strip → bus | Always | Nothing | `Strip[i].A1` ... `B3` = 1 |
| Bus A1-A5 → device | It is available; ASIO on A1 only | The bus's device | `Bus[i].device.*` |
| Bus B1-B3 → device | No: "other programs pick it up" | | |
| Anything else, or a route that exists | Nothing happens | | |

Moving A1 away from an ASIO device warns first which strips lose their ASIO inputs: beside the mouse, in the list of
the connector, at the selected line, and in the window for choosing the device, on both pages.

## Adding and taking off

| Chosen in the window for adding | On the page already? | Result |
|---|---|---|
| Application | No, or only because it has a session | In `applications`, without `strip`. The row says "On the page while it is open" if it has a session |
| Application | Added | Taken out of `applications`, with its waiting route and its "Show here too". What Windows does with it stays the same. It is listed for as long as it has a session |
| Input device, ASIO input | No | In `inputs` |
| Input device, ASIO input | Added, not in use | Taken out of `inputs` |
| Input device, ASIO input | A strip uses it | Stays; the row says "in use" |

None of this writes to Voicemeeter or Windows (FR-031a). Output devices work the same way with `outputs`; only the × on the page also takes off one in use.

## Removing a line

| Line | Written |
|---|---|
| Application, to the strip of its device | Back to the default device of Windows. In `applications` its strip is cleared, and it stays on the page. If the default device belongs to a strip, there is a line to that strip. If that is the same strip, removing is not possible: "it uses the default device of Windows, which is this strip" |
| Application, "Show here too" | Only that strip is taken out of `also` |
| Application, waiting | Its strip is cleared |
| System sounds | Not possible: Windows does not move them |
| Application that plays there by its own choice | Not possible: "change it in the settings of ..." |
| Microphone | The strip's input device is cleared |
| ASIO input | Each side of the strip that uses it is set to 0 |
| Strip → bus | The send = 0 |
| Bus → device | The bus's device is cleared. If strips lose their ASIO inputs by this, the page names them first |

No row writes a level, volume or mute (FR-022).

## Settings (stored)

| Field | Default | Rule |
|---|---|---|
| `applications.<file>.strip` | none | Now optional: 1 to 8. Without it, the application is only on this page, and the Mixer page lists it where it plays. `waiting` needs it |
| `outputs` | empty | Output devices the user added: `name` and `kind` (`wdm`, `ks`, `mme`, `asio`). No device twice |
| `inputs` | empty | Input devices the user added, in the same way. With kind `asio`, `name` is the number of the input, from 1 |
