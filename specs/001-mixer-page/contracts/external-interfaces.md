# Contract: Voicemeeter and Windows

These are all outside settings the application may read or change. Anything not listed is not touched.

## Voicemeeter Remote API

`i` is the strip or bus (0-7), `j` the bus (0-7).

| Parameter | Read | Write | Written when |
|---|---|---|---|
| `Strip[i].A1` ... `A5`, `B1` ... `B3` | yes | 0 or 1 | Cell button |
| `Strip[i].GainLayer[j]` | yes | -60 to +12 | Cell fader plus strip fader |
| `Strip[i].Mute`, `Bus[i].Mute` | yes | 0 or 1 | Mute button |
| `Bus[i].Gain` | yes | -60 to +12 | Bus fader, change of 6 dB or less and no fade running |
| `Bus[i].FadeTo` | no | `(dB, 300)` | Bus fader, change over 6 dB or while a fade runs |
| `Strip[i].Label`, `Bus[i].Label` | yes | text | Renaming |
| `Bus[0-4].device.name` | yes | no | |
| `Strip[0-4].device.name` | yes | no | The input device; empty for none |
| `Strip[0-4].device.type` | yes | no | Not documented, as for the buses |
| `Strip[0-4].device.wdm`, `.ks`, `.mme` | no | yes | Selects the input device by name; an empty name selects none |
| `Bus[0-4].device.type` | yes | no | Not documented. 1 MME, 3 WDM, 4 KS, 5 ASIO, as in the device list. If it cannot be read, only the name counts |
| `patch.asio[0-9]` | yes | 0 to 2 | ASIO patch in the window of A1 |
| `Strip[0-4].VAIO`, `Bus[0-4].VAIO` | yes | 1 | By itself, when Voicemeeter reports 0. If it cannot be read, it counts as on |
| `Bus[0-4].device.wdm`, `.ks`, `.mme` | no | device name; empty text for none | Output device list |
| `Bus[0].device.asio` | no | device name | Output device list, A1 only |

Functions used: `Login`, `Logout`, `GetVoicemeeterType`, `IsParametersDirty`, `GetParameterFloat`,
`GetParameterStringW`, `SetParameterFloat`, `SetParameterStringW`, `Output_GetDeviceNumber`,
`Output_GetDeviceDescW`.

| Result | Meaning for the application |
|---|---|
| 0 or more | Success |
| `Login` below 0 | Show the "cannot connect" message with the number |
| `IsParametersDirty` below 0, or any reading function below 0 | Voicemeeter is not available: show the disconnected message, and check again at the next step |
| `SetParameter...` 0, but the value does not change | Another program may have logged out: `Logout`, `Login`, write once more |
| `SetParameter...` -2 | As above |
| `SetParameter...` other negative | The change failed: show the error with the parameter's name, read again |

## Windows device names

| Pin | Playback device: original name | Belongs to | Recording device: original name | Belongs to |
|---|---|---|---|---|
| 1-5 | `Voicemeeter In 1` ... `In 5` | Strip 1-5 | `Voicemeeter Out A1` ... `A5` | A1-A5 |
| 6 | `Voicemeeter Input` | Strip 6 | `Voicemeeter Out B1` | B1 |
| 7 | `Voicemeeter AUX Input` | Strip 7 | `Voicemeeter Out B2` | B2 |
| 8 | `Voicemeeter VAIO3 Input` | Strip 8 | `Voicemeeter Out B3` | B3 |

- A device is only considered if its driver path contains `vbvoicemeetervaio` and a pin number. All other
  devices are ignored, so a physical device can never be renamed.
- Read: name, driver path, state. Written: name only, to match the name in Voicemeeter.
- Watched: added, removed, changed and renamed audio devices, through the documented `IMMNotificationClient`.
- The driver path property is not documented by Microsoft. It is only read.
- Pins 1-5 are missing without the VAIO Extension. That is not an error.

## What the interfaces offer to the rest of the application

Each has one real version and one fake for tests.

- `Remote`: check for changes, edition, read a number, read text, write a number, write text, sound level of a
  channel, list output devices.
- `DeviceNames`: list Voicemeeter's virtual devices with pin, id, name and default format; rename one by id; read the formats of
  one by id and set its default format; open the driver's control panel; report changed audio devices.
- The buffer of VAIO 1 to 8 is the number `VAIOLatency1` to `VAIOLatency8` in `HKCU\VB-Audio\VoiceMeeter`, in samples. It is
  written only while Voicemeeter is closed: `Command.Save`, `Command.Shutdown`, write, start `voicemeeter8x64.exe`,
  `Command.Load`, `Command.Restart`, then `Command.Save` again to compare. If no file appears within 2 seconds, `Logout`,
  `Login` and once more, as for other ignored changes.
- The control panel is `VBVoicemeeterVAIO_ControlPanel.exe` in Voicemeeter's folder, started with `-io0` to `-io7` for
  VAIO 1 to 8, as Voicemeeter itself does. It needs no administrator rights to open.

## Windows: applications and microphones

Used by `src/programs.rs`. Everything is documented except the device of one application.

| What | How |
|---|---|
| Applications on a playback device, their volume and mute | `IAudioSessionManager2`, `IAudioSessionControl2`, `ISimpleAudioVolume` |
| Volume and mute of a microphone | `IAudioEndpointVolume` |
| How loud an application or microphone is | `IAudioMeterInformation`, every 20 ms while a strip is open; Windows does not report it by itself |
| Icon of an application | `PrivateExtractIconsW`, `GetIconInfo`, `GetDIBits`; once for each application |
| When to read again | `IAudioSessionNotification`, `IAudioSessionEvents`, `IMMNotificationClient`; no regular reading except of the loudness |
| Device of one application | `Windows.Media.Internal.AudioPolicyConfig`, undocumented; only in `src/device_names.rs`. Windows remembers it |
