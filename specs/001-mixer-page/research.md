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
  in the registry. Call it directly, on one thread.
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

- **Decision**: Use the 8 per-bus levels (`GainLayer`) for everything. The overall level is the highest of them,
  and moving it moves all 8 equally.
- **Rationale**: The manual (page 101) says that in ABSOLUTE slider mode, the default and the user's current
  setting, moving a strip's main slider gives all 8 the same level. That would undo the separate levels that
  this page exists for. The manual (page 32) also says that the main slider shows the highest level, or the
  level of the selected bus. Reading the 8 levels avoids both effects.
- **Alternatives considered**: Writing `Strip[i].Gain`: loses the balance in the default mode. Switching
  Voicemeeter to RELATIVE: changes a setting the user did not ask to change (FR-012).
- **To test first**: That writing one per-bus level leaves the others alone.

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
- **Doubt**: Microsoft's documentation says that applications can read but not change this name. Only a real
  rename will settle it, so it is one of the first tasks.
- **Alternatives considered**: `IPolicyConfig`, undocumented: kept as fallback. Writing to the registry
  directly: Windows would not notice at once. VB-Audio's control panel: can only reset names.

## 9. Original names

- **Decision**: A fixed table of the 16 names the driver gives (see the
  [contract](./contracts/external-interfaces.md)).
- **Rationale**: Clearing a name must restore the original. A table needs no stored state. 14 of the 16 were
  read from the user's computer; the two renamed ones follow the same pattern.

## 10. Output devices for A1-A5

- **Decision**: Offer the WDM devices that Voicemeeter lists, and ASIO devices on A1 only, except Voicemeeter's
  own ASIO devices.
- **Rationale**: The manual recommends WDM (page 16) and allows ASIO on A1 (page 102). The same device also
  appears as MME and KS, which would only be confusing. The user's A1 is the ASIO device "Universal Audio
  Volt", so ASIO must be offered. Voicemeeter's own ASIO devices would feed it into itself.
- **Note**: A device chosen elsewhere as MME or KS is still shown by name. An unplugged one is recognised
  because Voicemeeter names it but no longer lists it.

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
