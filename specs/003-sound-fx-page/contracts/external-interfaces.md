# Contract: Additions for the Sound Fx Page

The contracts of the Mixer page stay valid: [Voicemeeter and Windows](../../001-mixer-page/contracts/external-interfaces.md),
[settings and log](../../001-mixer-page/contracts/settings-and-log.md). This page adds only the following.

## Voicemeeter

New parameters, read and written. `S` is `Strip[0]` to `Strip[4]`, `V` is `Strip[5]` to `Strip[7]`, `L` is any strip or bus.

| Type | Parameters |
|---|---|
| Reverb | `S.Reverb`; `Fx.Reverb.On`; `Bus[0-7].ReturnReverb` |
| Delay | `S.Delay`; `Fx.Delay.On`; `Bus[0-7].ReturnDelay` |
| Modulation | `S.fx_x`, `S.fx_y` |
| Colour | `S.Color_x`, `S.Color_y` |
| Vocal Remover | `Strip[6].Karaoke`: 0 off, 1 all (K-m), 2 keep some (K-1), 3 keep more (K-2), 4 voice range (K-v) |
| 6 bands | `L.EQ.on`, `L.EQ.AB` (only read), `L.EQ.channel[j].cell[0-5].on`, `.type`, `.f`, `.gain`, `.q`. `j` is 0-1 on `S` and 0-7 on buses |
| Bass, middle, treble | `V.EQGain1`, `V.EQGain2`, `V.EQGain3` |
| Noise Gate | `S.Gate`; `S.Gate.Threshold`, `.Damping`, `.BPSidechain`, `.Attack`, `.Hold`, `.Release` |
| Noise Remover | `S.Denoiser`; then `S.Pitch.On` if it was on, because Voicemeeter switches it off |
| Compressor | `S.Comp`; `S.Comp.GainIn`, `.Ratio`, `.Threshold`, `.Attack`, `.Release`, `.Knee`, `.GainOut`, `.MakeUp` |
| Limiter | `L.Limit` |
| Voice Changer | `S.Pitch.On`, `.DryWet`, `.PitchValue`, `.LoFormant`, `.MedFormant`, `.HiFormant` |

- Written only after a user action in the effects window or, for items that are on, on the Sound Fx page.
- Never written: `EQ.AB`, `EQ.channel[j].Trim` and `.Delay`, `PostReverb`, `PostDelay`, `Fx.*.AB`, `Denoiser.Bypass`,
  `Pitch.RecallPreset`, limiter types.
- Every value is limited to its own range before it is written, not to the -60 to +12 dB of volume sliders. Values to bring back are
  limited to what Voicemeeter itself allows, such as -36 to +18 dB for bands.

## `settings.toml`

```toml
# Items of the Sound Fx page, by name. "kind" decides which entries follow.
[effects."Clear voice"]
kind = "equalizer"
bands = [
    { shape = "low-cut", frequency = 80.0, level = 0.0, q = 3.0 },
    # ... exactly 6
]

[effects."Soft limit"]
kind = "limiter"
level = -6.0

[effects."Quiet room"]
kind = "noise-gate"
amount = 3.0            # or all of: threshold, damping, sidechain, attack, hold, release

# What is on, by strip or bus and by kind. "before" is what Voicemeeter gets back when it is switched off.
[uses.strip-1.limiter]
effect = "Soft limit"
before = { Limit = 12.0 }

# Buses the user has set for the shared reverb or delay, and what they get back with the last item that is switched off.
[returns.reverb.bus-1]
amount = 10.0
before = 0.0
```

- `kind` is what the data model calls a type, not one of the seven buttons: `reverb`, `delay`, `modulation`, `colour`, `vocal-remover`, `equalizer`, `tone`, `noise-gate`, `noise-remover`,
  `compressor`, `limiter`, `voice-changer`. Their entries and ranges are in the [data model](../data-model.md#types-and-their-values).
- `before` has Voicemeeter's parameter names without the strip or bus; for reverb and delay also `"Fx.Reverb.On"` or `"Fx.Delay.On"`. Channels of an equalizer that equal channel 0 are left out.
- Files from before this page still load. An older version of the application refuses a file with these entries.
- Errors that name the entry: an empty name, or one with spaces at its ends; two names that differ only in upper and lower case;
  an unknown kind or shape; a value out of range; amount and details together, or only some details; a use of an item that does
  not exist, has another kind or cannot be used there; a `before` with missing or unknown parameters;
  `returns` of another kind than reverb or delay, of something that is not a bus, or with an
  `amount` or `before` outside 0 to 10.

## Log

- Every value written is logged as before, also each step of a gradual change: `Strip[0].Limit: -20 → -17.9`.
- One line says why: `"Clear voice" on for Strip 1`, `off`, `edited`, `set again`.
