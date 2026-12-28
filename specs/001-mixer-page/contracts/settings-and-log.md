# Contract: Settings File and Log

Both are in `%APPDATA%\Voicemeeter Router\`.

## `settings.toml`

```toml
# "ask", "both" or "voicemeeter-only"
windows_rename = "ask"
# Draw with the graphics card. Read at start.
hardware_acceleration = true

[words]
strip = "Strip"
bus = "Bus"

# Positions of the faders in dB, -60 to 12. Written by the application.
[faders]
strips = [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]
cells = [[0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0], ...] # 8 strips of 8 buses
```

- A missing file or entry means the default. The file is created when the user first changes something.
- An unknown entry, a wrong type or a wrong value is an error. The application shows a window that names the
  file, the entry and the problem, does not use or overwrite the file, and does not open the page.
- The file is replaced as a whole through a temporary file, so a crash cannot leave half a file.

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
- When the log reaches 1 MB, at start or while running, it is renamed to `voicemeeter-router.old.log`, replacing
  the previous one, and a new one is started.
- A warning is written when two 20 ms steps are more than 50 ms apart.
