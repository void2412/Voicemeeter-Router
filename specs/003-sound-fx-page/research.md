# Research: Sound Fx Page

**Date**: 2026-12-30, on the user's computer (Windows 11, Voicemeeter Potato 3.1.3.4). With the user's permission, values were
written on Hardware In 5 and B3, and the shared reverb and delay were switched on for a short time. All were put back. "Manual" is the [Potato manual 3.1.3.4](https://vb-audio.com/Voicemeeter/VoicemeeterPotato_UserManual.pdf),
"header" is `VoicemeeterRemote.h` of VB-Audio's Remote API.

## 1. Which settings an effect has

- **Decision**: The parameters and ranges of the manual, pages 78-81. The list is in the
  [contract](./contracts/external-interfaces.md#voicemeeter).
- **Checked**: every one of them can be read, on all 8 strips and buses. They all had their neutral values, so these are
  known too: compressor ratio 1, auto make-up on, gate -60 dB, limiter +12 dB, equalizer bands at 50, 200, 800, 2000, 8000
  and 12000 Hz with 0 dB and Q 3.
- The API answers for places where Voicemeeter has no such control, such as a noise gate on a virtual strip. The table of the
  specification decides where an item can be used, not the API.
- **Tested**: a value outside its range is limited by Voicemeeter, not refused. Equalizer levels are the exception to the
  manual: it accepts and reports -36 to +18 dB. Items stay within -12 to +12 dB. Values to bring back can be outside that
  and are written as they were read.

## 2. The shapes of an equalizer band

- **Decision**: All 7 shapes, by the numbers in the header: 0 bell, 1 notch, 2 band only, 3 high cut, 4 low cut, 5 low shelf,
  6 high shelf. The manual gives only "0 to 6".
- The curve on the page is calculated with the usual formulas for such filters (Robert Bristow-Johnson's Audio EQ Cookbook),
  but with another Q, because Voicemeeter's means something else:

  | Shape | Q in the formula |
  |---|---|
  | Bell | Voicemeeter's Q / (2 × 10^(\|level\| / 40)) |
  | Notch, band only | Voicemeeter's Q / 2 |
  | Cuts, shelves | always 0.707. Voicemeeter ignores its Q here, so the page does not offer it |

- **Measured** at 192 kHz with a tone of -40 dB at 7 frequencies, a band at 1000 Hz: bell with Q 1, 3 and 10, all others with
  one or two values of Q. The formula differs by at most 0.2 dB, apart from the middle of the notch. Not measured: bands near
  the upper end and lower sample rates. Change in dB:

  | Shape, level, Q | 100 Hz | 500 | 840 | 1000 | 1190 | 2000 | 10000 |
  |---|---|---|---|---|---|---|---|
  | Bell, +12, 1 | 2.0 | 10.2 | 11.9 | 12.0 | 11.9 | 10.2 | 2.0 |
  | Bell, +12, 3 | 0.3 | 5.4 | 11.0 | 12.0 | 11.0 | 5.4 | 0.3 |
  | Bell, -12, 3 | -0.3 | -5.4 | -11.0 | -12.0 | -11.0 | -5.4 | -0.3 |
  | Bell, +12, 10 | 0.0 | 1.0 | 6.7 | 12.0 | 6.7 | 1.0 | 0.0 |
  | Notch, 3 | 0.0 | -0.8 | -6.6 | -67.8 | -6.6 | -0.8 | 0.0 |
  | Band only, 3 | -23.5 | -7.8 | -1.1 | 0.0 | -1.1 | -7.8 | -23.5 |
  | High cut, 1 and 3 | 0.0 | -0.3 | -1.8 | -3.0 | -4.8 | -12.3 | -40.0 |
  | Low cut, 1 and 3 | -39.8 | -12.3 | -4.8 | -3.0 | -1.8 | -0.3 | 0.0 |
  | Low shelf, +12, 1 and 3 | 12.0 | 11.1 | 7.8 | 6.0 | 4.2 | 0.9 | 0.0 |
  | High shelf, +12, 1 and 3 | 0.0 | 0.9 | 4.2 | 6.0 | 7.8 | 11.1 | 12.0 |

- An equalizer has 8 channels with bands of their own. Writing channel 0 changes only the left side
  ([VB-Audio forum](https://forum.vb-audio.com/viewtopic.php?p=2699)). So an item is written to channels 0 and 1 of a hardware
  strip, which is stereo, and to all 8 of a bus.

## 3. Reading what is on

- **Decision**: Voicemeeter's values are read again whenever it reports a change, as now, but only for the kinds that are in
  use. An item is on while the values it writes are the reported ones.
- **Measured**: 1920 values, the equalizers of all 8 buses, take 1.7 ms. One bus equalizer takes about 0.2 ms. That fits
  into a step of 20 ms.
- **Alternatives considered**: Reading everything always: works, but costs time for effects nobody uses.
- **Tested**: the 240 values of a bus equalizer are written in 0.1 ms and reported after 11 ms, differing by less than 0.001.
  So values count as equal within 0.01.
- The amount of compressor and noise gate sets the details. Measured at 8 amounts for the compressor and 7 for
  the gate, always exact, for an amount `a` above 0:

  | | Details |
  |---|---|
  | Compressor | ratio 1 + 0.3 a; the threshold goes back to neutral. The others were neutral already, so the building tests them once more |
  | Noise gate | threshold -50 + 3 a, hold 200 - 10 a, release 1250 - 100 a; damping, side chain and attack stay neutral |

  At 0 everything is neutral. Details do not change the amount. So an item with an amount is on while the details fit too.

## 4. Switching on and off without a jump

- **Decision**: Three rules, all inside the application, because `FadeTo` exists only for the main sliders:
  1. Levels in dB and amounts from 0 to 10 move in 15 steps of 20 ms, so 0.3 seconds, if they change by more than 6 dB or by
     more than 1. Smaller changes are written at once. A limiter goes down at once, because that protects.
  2. An equalizer that is off gets its bands first, without boosts. Then it is switched on, then the boosts rise. A band with a
     boost that jumps to another frequency or shape goes to 0 dB first: +12 dB at 100 Hz moved to 5000 Hz would
     otherwise make 5000 Hz 12 dB louder at once.
  3. The compressor's auto make-up is only changed while the ratio is 1, because it adds gain by itself.
- The amount of the compressor is a level too: it works with auto make-up and "gives a big boost" (manual, page 22).
- The noise remover is written in one step: it is no level, and every write switches the voice changer off (section 7).
- **Limit**: Taking away a cut, a notch or a noise gate can bring back sound at once, never louder than it is without the
  effect. The specification says so (FR-026). Dragging a boost across the curve moves it in small jumps, as in Voicemeeter's window.
- The existing rules for volume sliders in `mixer.rs` go by "Gain" in a parameter's name: -60 to +12 dB, 4.8 dB a step, a
  tolerance of 0.1. They must not apply to `Comp.GainIn`, `Comp.GainOut` and `EQGain1` to `EQGain3`.

## 5. Bringing back what was there

- **Decision**: Before the first item of a kind is switched on, all values of that kind are read and stored in the settings
  file with it. Switching off writes them back.
- The amount of compressor and noise gate replaces their details at once, so writing it first could make the sound jump. So the details that follow from the amount are written first,
  gradually, then the amount, and then the details that still differ.
- The values to bring back stay stored until Voicemeeter has confirmed them, so closing the application meanwhile loses nothing.
- Channels of an equalizer that are equal to channel 0 are not stored. This is the normal case and keeps the file readable:
  31 values instead of 241.
- **Limit**: Voicemeeter has two memories, A and B, for each equalizer. An item goes into the one that is selected. If the
  user selects the other one, the item is shown as changed.

- **Tested on the real Voicemeeter (2026-12-30)**, on Hardware In 5 and B3, with the test `real_voicemeeter_effects` in
  `src/fx.rs`: each of the 10 types that fit there was switched on and off. Voicemeeter had exactly the wanted values, no
  other effect, volume or mute changed, and afterwards every value was as before. Without gradual steps a change takes 0.02
  seconds, with them 0.3 to 0.65. "Bass, middle, treble" and "Vocal Remover" exist on virtual strips only, so they were
  tested with the fake alone.
- **An amount always resets the details**, also when the same amount is written again: input and output gain go to 0 dB, attack
  to 10 ms and knee to 0.5 for a compressor. Writing an amount whose details are already there changes nothing.

## 6. Reverb and delay

- **Decision**: An item writes the amount the strip sends and switches the shared reverb or delay on. The buses have a switch
  for `ReturnReverb` or `ReturnDelay`: 0 is off, everything else is on, and switching on writes 10.
- **C5 in place of the delay**: the application cannot know. No parameter tells it (tried: `Fx.C5.On`, `Fx.C5`, `Option.C5` and
  others give "unknown"). The API document says only that delay instructions then act on C5. The header has a field for it
  in the network protocol VBAN, which the constitution rules out. So the page and the window say it beside each Delay item.
- **Measured**: 10 does not make it louder. With send and return at 10, the reverb of a noise is 0.3 dB quieter than the noise;
  for single tones it is between 2.8 dB quieter and 1.4 dB louder. Both amounts are linear: 5 is 6 dB less, 1 is 20 dB less.
- **The delay is silent until it is set up.** With send and return at 10 nothing came back, because all 4 echoes ("taps") are
  off in this Voicemeeter's delay settings (seen in a file saved with `Command.Save`). No parameter reads or changes
  them. The note beside each Delay item names this as well as C5. The application does not select the delay's memory B, which has an
  echo here, because the user may have made settings in either.

## 7. Noise remover and voice changer together

- **Known**: In Voicemeeter's window, turning the denoiser knob switches the voice changer off (manual, page 26).
- **Tested**: the API does the same, also with `Denoiser.Threshold`, which is the same value under another name. Writing
  `Pitch.On` afterwards switches the voice changer on again, and both stay on.
- **Decision**: They are separate places. If the voice changer was on, `Pitch.On` is written directly after each write of the
  noise remover. Whether this can be heard as a short gap has to be judged by ear (quickstart).

## 8. Where things are stored

- **Decision**: In `settings.toml`: the items by name, and for each strip or bus what is on with the values to bring back.
  The name as the key makes names unique; upper and lower case is checked when loading.
- **Alternatives considered**: A file for each item: several files, against Principle IV. An identifier for each item: harder to
  read and edit by hand, and renaming is rare enough to change the name in all places at once.

## 9. Page and window

- Everything needed is in the library already used: buttons, switches, sliders, text fields, lists to choose from, questions
  with yes and no, and drawing of curves, as on the Audio Flow page. No new dependency.
- Colour and Modulation are two sliders each, not a panel with a point: they work with the keyboard, and a panel would have
  to be explained as well. Voicemeeter's window shows the panel.
