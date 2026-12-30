# Contract: Additions for the Audio Flow Page

The contracts of the Mixer page stay valid: [Voicemeeter and Windows](../../001-mixer-page/contracts/external-interfaces.md),
[settings and log](../../001-mixer-page/contracts/settings-and-log.md). This page adds only the following.

## Voicemeeter

No new parameters. New reasons to write existing ones:

| Parameter | Written when |
|---|---|
| `Strip[i].A1` ... `B3` | Strip dropped on a bus; line removed |
| `Strip[0-4].device.wdm`, `.ks`, `.mme` | Microphone dropped on a strip; line removed |
| `patch.asio[0-9]` | ASIO input dropped on a strip (both sides); line removed (sides that use it) |
| `Bus[0-4].device.*` | Bus dropped on a device; line removed |

## Windows

| What | How |
|---|---|
| Volume, mute and loudness of a playback device | `IAudioEndpointVolume`, `IAudioMeterInformation`, as for microphones. Documented |

The loudness of applications, microphones and the playback devices on the page is read every 20 ms while this page is shown and the window is not minimized.

## `settings.toml`

```toml
# Added with "Add application or device", without a route: "strip" may be missing.
[applications."player.exe"]
title = "Player"

# Devices added with "Add Output". Kinds: "wdm", "ks", "mme", "asio".
[[outputs]]
name = "Speakers (Example)"
kind = "wdm"

# Devices added with "Add application or device". For "asio", the name is the number of the input.
[[inputs]]
name = "Microphone (Example)"
kind = "wdm"
```

- Files from before this page still load. An older version of the application refuses a file with these entries and names them.
- `waiting = true` without `strip`, an unknown kind, a device listed twice, an empty name, and an `asio` input whose name is not
  a number from 1 are errors that name the entry. `also` is valid without `strip`.

## Log

Writes to playback devices are logged like those of microphones: `Windows volume of "Speakers (Example)": 100% → 80%`.
