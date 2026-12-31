# Research: Mixer Page

**Date**: 2026-12-29. Checked on the user's computer unless a source is given: Windows 11 (10.0.26100),
Voicemeeter Potato 3.1.3.4, VAIO driver 3.5.2.0. Only reading was done there; no setting was changed.

## 1. User interface library

- **Decision**: `gpui-kit` 1.2.0, pinned to that exact version, with its default official GPUI 0.3.0.
- **Rationale**: GPUI is required by the constitution but has no sliders, text fields or lists. GPUI Kit is
  built on it and has all of them, including a title bar with minimise, maximise and close. Its slider
  supports the arrow, Page Up/Down, Home and End keys. A test window with 64 sliders and 64 buttons compiled
  in 76 seconds, ran, and used about 110 MB of memory and almost no processor time while idle. The release
  build is one 19 MB file that needs only DLLs that come with Windows. Licence: Apache-2.0.
- **Alternatives considered**: GPUI alone, which would mean writing and testing our own slider, text field and
  list. `gpui-fast`, a faster variant that is not the official one and is not needed here.
- **Note**: GPUI is before version 1.0 and its updates can break code, hence the exact version.

## 2. Talking to Voicemeeter

- **Decision**: Load `VoicemeeterRemote64.dll` from Voicemeeter's own folder, found through its uninstall entry
  in the registry. Call it directly, on one thread, except for the output device list (see 10).
- **Rationale**: VB-Audio recommends the installed DLL. Its functions do not block, and the "did anything
  change" function must always be called from the same thread. About 10 functions are needed.
- **Alternatives considered**: The `voicemeeter` crate, which adds a dependency for a few declarations. Copying
  the DLL into the project, which VB-Audio warns against.

## 3. Noticing changes

- **Decision**: Ask every 20 ms and read everything again when something changed.
- **Rationale**: The official header recommends 10 to 20 ms. Reading 144 values took 0.24 ms the first time and
  0.03 ms the second.
- **Alternatives considered**: Reading only what changed: the API does not say what changed.

## 4. Connecting and disconnecting

- **Decision**: Log in once at start and log out once at the end. The return value of the change check says
  whether Voicemeeter is running. Then the edition is checked; only Potato is accepted.
- **Rationale**: The API document says that one login stays valid while Voicemeeter closes and starts again.

## 5. Strip levels

- **Decision**: Use the 8 per-bus levels (`GainLayer`) for everything. Each is the sum of the strip's and the
  cell's fader, whose positions belong to the application. Until 2026-12-29 the strip's fader was the highest of
  the 8 and moved the cells' faders; the user asked for independent ones, as in Wave Link.
- **Rationale**: The manual (page 101) says that in ABSOLUTE slider mode, the default and the user's current
  setting, moving a strip's main slider gives all 8 the same level. That would undo the separate levels that
  this page exists for. The manual (page 32) also says that the main slider shows the highest level, or the
  level of the selected bus. Reading the 8 levels avoids both effects.
- **Alternatives considered**: Writing `Strip[i].Gain`: loses the balance in the default mode. Switching
  Voicemeeter to RELATIVE: changes a setting the user did not ask to change (FR-012).
- **Tested** (T008, 2026-12-29): Lowering `Strip[2].GainLayer[4]` by 1 dB left the other 7 levels and `Gain` at 0.
  The highest level did not change in this test, so `Gain` was expected to stay.

## 6. Fades

- **Decision**: `FadeTo` with 300 ms on buses. For per-bus strip levels, the application moves towards the
  target by at most 4.8 dB every 20 ms.
- **Rationale**: The API document (September 2026) lists `FadeTo` only for main sliders. The same small steps
  also cover fast dragging, so no separate case is needed.

## 7. Which Windows device belongs to which strip or bus

- **Decision**: Read the driver's pin path from the device property `{233164c8-1b2c-4c7d-bc68-b671687a2567},1`.
  It contains `_out1_wave_` to `_out8_wave_` for playback and `_in1_wave_` to `_in8_wave_` for recording.
- **Rationale**: All 16 devices have it, and it was unchanged on the two devices the user had renamed to `Test
  Input` and `Test Output` (pins 5). Names cannot be used, because this feature changes them.
- **Alternatives considered**: Windows' device id: differs on every computer and changes after a driver
  reinstall. Position in a list: not guaranteed.
- **Note**: The property is not documented by Microsoft. If a device's pin cannot be read, that strip or bus is
  treated as having no Windows device, and nothing is renamed by guessing.

## 8. Renaming a Windows device

- **Decision**: Open the device's properties for writing and set its name (`PKEY_Device_DeviceDesc`) through
  the documented `IPropertyStore`.
- **Rationale**: Opening for writing succeeded without administrator rights, and Windows' permissions let
  ordinary users set values there. The user's own test showed that a changed name survives a restart.
- **Tested** (T009, 2026-12-29): A normal user can rename a device this way, although Microsoft's documentation
  says that applications can only read this name. Windows reported the change through its device notifications.
- **Alternatives considered**: `IPolicyConfig`, undocumented: not needed. Writing to the registry
  directly: Windows would not notice at once. VB-Audio's control panel: can only reset names.

## 9. Original names

- **Decision**: A fixed table of the 16 names the driver gives (see the
  [contract](./contracts/external-interfaces.md)).
- **Rationale**: Clearing a name must restore the original. A table needs no stored state. 14 of the 16 were
  read from the user's computer; the two renamed ones follow the same pattern.

## 10. Output devices for A1-A5

- **Decision**: Offer the WDM, KS and MME devices that Voicemeeter lists, and ASIO devices on A1 only, except
  Voicemeeter's own ASIO devices. The user asked for the same sections as in Voicemeeter on 2026-12-29; before, only
  WDM and ASIO were planned.
- **Rationale**: The manual allows ASIO only on A1 (page 102). The same device can appear in several sections, so the
  kind must be known to mark the right one. `Bus[i].device.type` is not documented, but gave 5 for the user's ASIO
  device, the number the device list uses for ASIO. The user's A1 is the ASIO device "Universal Audio
  Volt", so ASIO must be offered. Voicemeeter's own ASIO devices would feed it into itself.
- **Note**: An unplugged device is recognised
  because Voicemeeter names it but no longer lists it.
- **Reading the list**: In the background, because it took 80 ms for 27 devices, on this thread or another. The
  API document says that functions may be used from several threads unless noted, and this one has no note.
- **When to read it again**: When Windows sends a device notification, as the user asked on 2026-12-29. Reading it
  every 600 ms would keep about an eighth of one processor core busy for nothing. The same notifications report
  changed device names. An ASIO driver that is installed without any Windows audio device sends none; it
  appears after a restart of the application.

## 10a. Changes ignored after another program logs out

- **Found** on 2026-12-29 with `patch.asio[9]` of an unused strip: while a second program is logged in, everything
  works. After it has logged out, `SetParameterFloat` still returns 0 but changes nothing, also 3 seconds later. Reading
  still works.
- **Decision**: `Logout` and `Login`, then write once more, but only after a change was not confirmed. This takes about
  0.25 seconds, in which the window stands still. Values were right at once after 10 of 10 logins.
- **Alternatives**: `Login` without `Logout` returns -2 and does not help. Voicemeeter does not report that another
  program has left, so it cannot be done earlier.
- **Limit**: The new login includes a logout, so it has the same effect on other programs that are logged in.

## 10b. VAIO buffer and sample rate

- **Found** on 2026-12-29: Voicemeeter has one buffer ("latency") for each VAIO, shared by a strip and its bus. It keeps them
  in `HKCU\VB-Audio\VoiceMeeter`, `VAIOLatency1` to `VAIOLatency8`. The Remote API has no parameter for them.
- **Works** (VAIO 5 and 6): Change the value while Voicemeeter is closed and start it. The new buffer is in use after the next
  start of the sound engine with that VAIO switched on. Administrator rights are not needed. Voicemeeter was back after
  about 2 seconds.
- **Does not work** (VAIO 5 and 6): Changing the value while Voicemeeter runs, followed by `Command.Restart`, by `Command.Load`
  and `Command.Restart`, or by switching the VAIO extension off and on and `Command.Restart`.
- **Side effect of a restart**: Voicemeeter can be set to load one settings file at every start (`VMP_UseStartupFile`). Then a
  restart undoes everything changed since that file was saved: names, levels, VAIO extensions and the ASIO patch.
  `Command.Save` before and `Command.Load` after brought back exactly the same settings.
- **Not possible**: Voicemeeter and its panel give the value to the driver directly. That interface is not documented, and
  Voicemeeter's licence forbids disassembling the programs to find it.
- **Sample rate**: The driver has one internal rate for all 8 VAIOs. Its control panel changes it only as an administrator.
  The rate of a single strip or bus is the format of its Windows device.

## 11. Settings and log

- **Decision**: TOML in the user's application data folder. The log is a text file beside it, and is started
  anew at 1 MB with one older file kept.
- **Rationale**: Readable, editable and allowed by Principle IV.
- **Alternatives considered**: A logging library: about 30 lines do the job.

## Sources

- [Voicemeeter Remote API document, September 2026](https://download.vb-audio.com/Download_CABLE/VoicemeeterRemoteAPI.pdf)
- [Voicemeeter SDK with the official header](https://github.com/vburel2018/Voicemeeter-SDK)
- [Voicemeeter Potato manual 3.1.3.4](https://vb-audio.com/Voicemeeter/VoicemeeterPotato_UserManual.pdf)
- [GPUI](https://github.com/zed-industries/gpui) and [GPUI Kit](https://github.com/longbridge/gpui-kit)
- [Microsoft: device properties](https://github.com/MicrosoftDocs/win32/blob/docs/desktop-src/CoreAudio/device-properties.md)

## Formats in Windows

- **Decision**: Ask the driver with `IAudioClient::IsFormatSupported` in exclusive mode for 16, 24 and 32 bits at
  the 13 usual rates. Set a format with `IPolicyConfig::SetDeviceFormat`, then read it back.
- **Result, 2026-12-29**: All 16 devices offer 16 and 24 bits from 11025 to 192000 Hz. Reading takes about 7 ms
  per device and is done once, when a properties window opens. `IPolicyConfig::GetDeviceFormat` agrees with the
  documented device property on all 16 devices. The user changed
  the device of strip 1 from 48000 to 192000 Hz from the application; Windows reports the new format.

## Sound levels

- **Decision**: Read `VBVMR_GetLevel` in every 20 ms step: strips before their fader (type 0), buses at the
  output (type 3). A cell shows the strip's level plus its `GainLayer`, because Voicemeeter measures no cells.
- **Result, 2026-12-29**: 166 values take 0.04 ms. A strip at -31.6 dB with a `GainLayer` of 1.5 dB left its bus at
  -30.1 dB.
- **Drawing**: The bars are a layer of their own over the page, so a movement does not draw the page again. With
  sound playing this lowered the load from 13.5% to 4.8% of one core (32 logical processors). Nothing is read
  or drawn for the meters while the window is minimized.
- **Open**: All buses were at 0 dB, so it is not known yet whether type 3 is measured after the bus fader.

## Hardware acceleration

- **Finding**: GPUI always draws with Direct3D 11 on the first graphics card and has no setting for anything else.
- **Decision**: `vendor/gpui_renderer_d3d11` is the published 0.3.0 package (Apache-2.0) with one change in
  `directx_devices.rs`: if `VOICEMEETER_ROUTER_SOFTWARE_DRAWING` is set, it uses WARP, the software adapter of Windows.
  `main.rs` sets it from `hardware_acceleration` in the settings.
- **Result, 2026-12-29**: with the graphics card 4.8% of one core, without it 30 to 70%.
- **Cost**: The copy must be renewed whenever gpui-kit is updated to another version of the package.

## Applications under a strip

- **Decision**: List the audio sessions of each playback device. An application belongs to the devices where it is heard
  with a sound of its own. While it is silent, it belongs to the device chosen for it, else to where it was heard last,
  else to where it has an active session, else to the default.
- **Changed on 2027-01-01**: The user wants to see every session, as Voicemeeter's Windows Audio Map does, also those of Discord's
  clips. An application is now listed at each device where it has one. What is heard still decides whether it has moved completely.
- **Limit**: Which connections are from before a move is only known until this application closes. After that they are listed again.
- **Rationale**: On the user's computer, Steam has a silent session on all 17 playback devices, and Discord has an active
  one wherever a game plays, because it records that game for its clips. Such a session looks like any other in
  Windows, but its peak is exactly that of the recorded game (measured: 0.055475872 for both, in every sample but the
  first 0.1 s of a recording). It also follows the game to another device. So a peak that another application has at the
  same moment does not count.
- **Cost**: Reading 45 sessions took 18 ms, and it is only done after a notification. Peaks are read every 20 ms, but only
  while a strip is open.
- **Decision**: An application whose sessions have a name that begins with its own has several streams, and stays at every
  device where it was heard. Without that, it jumped between their strips, because only the stream that played counted.
  Other names are no use: a video player uses the title of the video.
- **Limit**: Steam is listed under every strip, as in the audio map. The user knows this; it is for later.
- **Limit**: The name does not always tell the streams apart. On the user's computer, one application gives the same name
  to two streams on two devices (recorded on 2026-12-30), so both strips show the name of the application.
- **Limit**: Windows chooses a device for a whole application, so its streams cannot be moved one by one.
- **Decision**: An application is known by its file name, not its folder, because Discord changes its folder with updates.
- **Decision**: No slider for ASIO inputs. ASIO passes by the Windows volume, and Voicemeeter has no volume for a
  single input of a strip.
- **Source**: the interface for the device of one application was taken from the source code of
  [EarTrumpet](https://github.com/File-New-Project/EarTrumpet). No code was copied.
