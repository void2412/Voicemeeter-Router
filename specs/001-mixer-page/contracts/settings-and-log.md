# Contract: Settings File and Log

Both are in `%APPDATA%\Voicemeeter Router\`.

## `settings.toml`

```toml
# "ask", "both" or "voicemeeter-only"
windows_rename = "ask"
# Draw with the graphics card. Read at start.
hardware_acceleration = true
# Whether closing the window hides it in the tray. false: it ends the application.
keep_in_tray = true
# The notification that the application is still running in the tray was shown. Missing until then.
tray_notice_shown = true

[words]
strip = "Strip"
bus = "Bus"

# Positions of the faders in dB, -60 to 12. Written by the application.
[faders]
strips = [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]
cells = [[0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0], ...] # 8 strips of 8 buses

# The strips from top to bottom and the buses from left to right, each number from 1 to 8 once.
[order]
strips = [1, 8, 2, 3, 4, 5, 6, 7]
buses = [1, 2, 3, 4, 5, 6, 7, 8]

# Applications the user put under a strip (1 to 8), by their file name in small letters. "waiting" until the application
# opens an audio device for the first time; then it is moved there once.
[applications."discord.exe"]
title = "Discord"
strip = 7
# Other strips to show it under, for a program that plays on several devices of its own choice. May be missing.
also = [2, 3]
waiting = true
# Where it was last seen; only for its icon. May be missing.
file = "C:/Example/Discord.exe"

# Icons the user chose, for strip-1 to strip-8 and bus-1 (A1) to bus-8 (B3): microphone, headphones, speaker, system,
# music, browser, voice-chat, sound-effects, game, stream, video, camera, alerts, phone, instrument, reader, cable or star.
[icons]
strip-6 = "music"

# Buffers in samples, vaio-1 (strip 1 and A1) to vaio-8 (strip 8 and B3):
# 768, 1024, 1536, 2048, 3072, 4096, 5120, 6144 or 7168.
[buffers]
vaio-6 = 7168

# Formats the user chose for Voicemeeter's devices in Windows: strip-1 to strip-8, bus-1 (A1) to bus-8 (B3).
[formats.strip-6]
bits = 24
rate = 48000

# What keys do in every program. Actions, names of keys and rules: contract of spec 006.
[[hotkeys]]
action = "push-to-talk"
keys = ["Ctrl", "M"]
apply_to = ["strip-2", "strip-1/bus-6"]

# Microphone icons in the tray, mic-1 to mic-999. All entries: contract of spec 007.
[mics.mic-1]
apply_to = ["strip-1"]
```

- A missing file or entry means the default. The file is created when the user first changes something.
- An unknown entry, a wrong type or a wrong value is an error. The application shows a window that names the
  file, the entry and the problem, does not use or overwrite the file, and does not open the page.
- The file is replaced as a whole through a temporary file, so a crash cannot leave half a file.

## `mic-trays`

Folder with the copies of pictures and sounds that the user chose for a mic tray: [contract of spec 007](../../007-mic-tray-page/contracts/external-interfaces.md#folder-mic-trays-beside-settingstoml).

## `before-buffer-change.xml`

Voicemeeter's own settings from before the last change of a buffer. If they do not come back by themselves, load the file
in Voicemeeter. `after-buffer-change.xml` is only there when they did not.

## `voicemeeter-router.log`

One line for each event, in local time:

```text
2026-12-29 06:10:02.120 INFO Strip[0].A1: 0 → 1
2026-12-29 06:10:03.480 INFO Strip[0].GainLayer[0]: -3.0 → -3.5
2026-12-29 06:10:05.010 INFO Strip[5].Label: "Main PC" → "Desktop"
2026-12-29 06:10:05.030 INFO Windows playback pin 6: "Voicemeeter Input" → "Desktop"
2026-12-29 06:10:06.100 INFO Windows playback pin 6 format: 2 channels, 24 bit, 48000 Hz (Studio Quality) → 2 channels, 16 bit, 48000 Hz (DVD Quality)
2026-12-29 06:10:07.300 WARN 73 ms between two steps
2026-12-29 06:10:09.700 ERROR Bus[1].device.wdm: "" → "Speakers" failed (-1)
```

- Every write is logged, including each step of a fade the application makes itself.
- What a hotkey mutes is logged as every other write. How many hotkeys there are and the part with administrator rights:
  [contract of spec 006](../../006-hotkeys-page/contracts/external-interfaces.md#log). Keys are never logged.
- What a mic tray shows and plays: [contract of spec 007](../../007-mic-tray-page/contracts/external-interfaces.md#log).
- When the log reaches 1 MB, at start or while running, it is renamed to `voicemeeter-router.old.log`, replacing
  the previous one, and a new one is started.
- A warning is written when two 20 ms steps are more than 50 ms apart.
