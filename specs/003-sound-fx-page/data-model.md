# Data Model: Sound Fx Page

Strip, Bus and Pending change are those of [the Mixer page](../001-mixer-page/data-model.md). Parameter names and the file format
are in [the contract](./contracts/external-interfaces.md).

## Item

A named sound setting. Stored.

| Field | Rule |
|---|---|
| `Item.name` | Required, without spaces at both ends. Unique among all items, ignoring upper and lower case |
| `Item.effect` | One of the types below. Its type never changes |

### Types and their values

A new item has the neutral value. A value outside its range is refused, on the page and when the file is loaded.

| Button | Type | Values: range, neutral value | Can be used on |
|---|---|---|---|
| Effect | Reverb | `amount` 0 to 10, 0 | Hardware In 1-5 |
| Effect | Delay | `amount` 0 to 10, 0 | Hardware In 1-5 |
| Effect | Modulation | `x` -0.5 to 0.5, 0; `y` 0 to 1, 0 | Hardware In 1-5 |
| Effect | Colour | `x` -0.5 to 0.5, 0; `y` 0 to 1, 0 | Hardware In 1-5 |
| Effect | Vocal Remover | `mode` off, all, keep some, keep more, voice range; off | Virtual In 2 |
| Equalizer | 6 bands | `bands`: exactly 6 of Band | Hardware In 1-5, all buses |
| Equalizer | Bass, middle, treble | `bass`, `middle`, `treble`: each -12 to +12 dB, 0 | Virtual In 1-3 |
| Noise Gate | Noise Gate | `amount` 0 to 10, 0; or the details | Hardware In 1-5 |
| Noise Remover | Noise Remover | `amount` 0 to 10, 0 | Hardware In 1-5 |
| Compressor | Compressor | `amount` 0 to 10, 0; or the details | Hardware In 1-5 |
| Limiter | Limiter | `level` -40 to +12 dB, +12 | All strips; buses only from -20 dB |
| Voice Changer | Voice Changer | `mix` -100 to 100 %, 100; `pitch`, `low`, `middle`, `high`: each -12 to +12 semitones, 0 | Hardware In 1-5 |

An item has either an amount or all details, never both.

| Details of | Values: range, neutral value |
|---|---|
| Noise Gate | `threshold` -60 to -10 dB, -60; `damping` -60 to -10 dB, -60; `sidechain` 100 to 4000 Hz, 100; `attack` 0 to 1000 ms, 10; `hold` 0 to 5000 ms, 200; `release` 0 to 5000 ms, 1250 |
| Compressor | `gain_in` -24 to +24 dB, 0; `ratio` 1 to 8, 1; `threshold` -40 to -3 dB, -40; `attack` 0 to 200 ms, 10; `release` 0 to 5000 ms, 50; `knee` 0 to 1, 0.5; `gain_out` -24 to +24 dB, 0; `make_up` on or off, on |

**Band** of a 6-band equalizer:

| Field | Range | Neutral, bands 1 to 6 |
|---|---|---|
| `Band.shape` | bell, notch, band, high cut, low cut, low shelf, high shelf | bell |
| `Band.frequency` | 20 to 20000 Hz | 50, 200, 800, 2000, 8000, 12000 |
| `Band.level` | -12 to +12 dB. Used only by bell and the shelves; the others write 0 | 0 |
| `Band.q` | 1 to 100. Used only by bell, notch and band; the others write 3 | 3 |

## Place

Where Voicemeeter holds the values of one type: a strip or bus together with a type. At most one item can be on in each place, so
types that differ work together (FR-021).

## Use

An item switched on in a place. Stored, at most one for each place.

| Field | Rule |
|---|---|
| `Use.effect` | Name of an existing item that has the type of the place and can be used there |
| `Use.before` | All values of that type in Voicemeeter before the first item was switched on there. Kept when another item replaces it. For Reverb and Delay also whether the shared one was on; if another strip has a Use of the same type, that is copied from there, so the order of switching off does not matter |

### States

Not stored. Worked out from the reported values.

| State | When | Shown |
|---|---|---|
| Off | There is no Use | Switch off |
| On | Voicemeeter has every value the item writes, within 0.01, or the application is just writing them. With an amount, also the [details that follow from it](./research.md#3-reading-what-is-on) | Switch on |
| Changed | At least one value differs | "Changed in Voicemeeter", "Set again", "Switch off" |
| Unknown | Voicemeeter is not connected | Switches unavailable, with the reason |

While an item is edited, the values on the page count as the item's values.

| Action | From | Written to Voicemeeter | Stored |
|---|---|---|---|
| Switch on | Off | The item's values | Use, with the values that were there |
| Switch on another item | On, Changed | The new item's values | On: `effect` only. Changed: also `before`, from the values that are there now |
| Set again | Changed | The item's values | Nothing |
| Switch off | On | `before` | The Use is removed when Voicemeeter has confirmed `before` |
| Switch off | Changed | Nothing | The Use is removed |
| Change a value on the page | On | That value | Nothing |
| Cancel | On | The saved values | Nothing |
| Save | On | Nothing more | The item |
| Save, where it no longer fits | On | `before` | The Use is removed as when switching off, then the item is saved |
| Save, where it no longer fits | Changed | Nothing | The item; the Use is removed |
| Delete, after a question | On | `before` | The Uses are removed as when switching off, then the item |
| Delete, after a question | Changed | Nothing | Item and its Uses are removed |
| Rename | Any | Nothing | The name, in the item and its Uses |

- A place that is Changed when editing begins, or becomes so meanwhile, gets nothing from the page.
- The Use is stored before anything is written to Voicemeeter. If it cannot be saved, nothing is written. So the values to bring
  back are never lost.
- While the state is Unknown, an item with a Use cannot be deleted, and it cannot be saved with values that no longer fit there.
- While something is switched off, it is shown as off. If the application ends before Voicemeeter has confirmed, the Use is
  still stored, so "Set again" and then "Switch off" bring the old values back.
- A refused or ignored value ends the change with one message that names the item and the place. The Use stays, and the state
  follows from what Voicemeeter reports.

## Change of an effect

What the application is writing for one place. Not stored. It is a list of stages; each stage begins when Voicemeeter has
confirmed the one before. A newer change of the same place replaces it.

| Change | Stages |
|---|---|
| 6-band equalizer that is off | 1. Bands, with levels not above 0. 2. Equalizer on. 3. Levels |
| 6-band equalizer that is on | 1. Levels above 0 of bands that jump go to 0. 2. All bands, with those levels still at 0. 3. Those levels. Without such a band, everything in one stage |
| Back to an equalizer that was off | 1. Levels to 0. 2. Equalizer off. 3. Bands and levels, at once |
| Compressor, Noise Gate | 1. The details, for an amount those that [follow from it](./research.md#3-reading-what-is-on). 2. The amount. 3. Details that still differ, only when going back. If Voicemeeter has the amount already, or the item has none, only the details in one stage |
| Another `make_up`, whenever details are written | First ratio 1, then `make_up`, then the other details |
| Reverb, Delay | 1. Shared reverb or delay on. 2. Amount |
| Reverb, Delay off | 1. `before` of the strip. 2. Shared one back to what it was, if no other strip has a Use of it |
| Noise Remover while the voice changer is on, or about to be | 1. `Denoiser` and directly after it `Pitch.On` |
| Everything else | 1. All values |

A band jumps if its shape changes, or if its frequency or Q changes by more than a quarter.

An amount in Voicemeeter replaces the details. It is written when they are already the ones that follow from it, so this cannot be
heard.

Pace: levels in dB that change by more than 6 dB, and amounts that change by more than 1, take 15 steps of 20 ms. The ratio of the
compressor always does. A limiter goes down at once, and the noise remover changes at once. Everything else is written at once.

## Bus that plays reverb or delay

`Bus[i].ReturnReverb` and `Bus[i].ReturnDelay` in Voicemeeter. On while above 0. Switching on in the window of a strip writes
10, switching off 0; the sliders in the window of a bus write any value from 0 to 10. All with the pace of an amount.

Stored for a bus the user has set while an item of that type is on: `amount`, the choice, and `before`, what the bus had, both 0 to
10. Not stored when both are 0. Set without such an item, it is only written to Voicemeeter, and an older choice is forgotten.

- The last item of that type is switched off or deleted: the bus gets `before` back. If Voicemeeter has something else than the
  choice by then, that stays and the choice is forgotten.
- The first one is switched on: `before` becomes what the bus has now, and the choice is written again.
- The last saved item of that type is deleted: the choice is forgotten.

## Editor

One item at a time on the page. Not stored.

| Field | Rule |
|---|---|
| Name, values | A copy of the item, or neutral values for a new one |
| Unsaved | They differ from the stored item. Then leaving the page, choosing another kind or item, or "Exit" in the tray menu asks: "Save", "Discard" or "Cancel" |
