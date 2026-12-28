# Terminology: Voicemeeter Potato and Elgato Wave Link

Reference for specs, plans and discussion. It is not a feature specification.

| Voicemeeter (Potato + VAIO Extension) | Elgato Wave Link (3.0) | Meaning |
|---|---|---|
| **Strip** (Hardware In 1-5, Virtual In 1-3) | **Input Channel** (Mic, Game, Browser, Voice Chat, etc.) | One audio input |
| **Bus** (A1-A5, B1-B3) | **Mix** (Monitor Mix, Stream Mix, MicrophoneFX, custom mixes) | One audio output that inputs are combined into |
| **Bus send toggles** (A1-A5, B1-B3 buttons on strips) | **Mix routing / sliders** (per-channel Monitor/Stream toggles and faders) | Which inputs go to which output |
| **Top A1-A5** (Hardware Out / Virtual VAIO Out selectors) | **Mix output device dropdown** (e.g. Monitor Mix hardware output selector) | The device an output plays on |

## Notes

- Wave Link's mix names depend on the version. Elgato's current guide describes Personal, Chat and
  Stream mixes; older Elgato help describes Monitor, Stream and MicrophoneFX.
- The VAIO Extension is an optional, separately licensed Voicemeeter add-on. It adds virtual devices
  that can be used with Hardware In 1-5 and A1-A5; the number of strips and buses stays the same.
- B1-B3 have no output device selector. Other applications pick them as an input.

## Decisions for the application (2026-12-28)

- The wording shown in the application will be customisable by the user. The defaults are "Strip"
  and "Bus" (spec 001).
- Renaming a strip or bus also renames it in Voicemeeter and renames its Voicemeeter virtual device in
  Windows (spec 001).
- Page layouts follow pictures supplied by the user. Mixer is spec 001, Audio Flow is spec 002 and Sound Fx
  is spec 003. TODO(AUDIO_MAP): Audio Map comes after a usable version is running.
- Code, logs and parameter names keep Voicemeeter's own names, whatever wording is displayed
  (constitution, Principle III).

## Sources

- [Elgato: Wave Link 3.0 software overview](https://www.elgato.com/us/en/explorer/products/wave/wave-link-3-0-software-overview/)
- [Elgato help: Wave Link output mixes](https://help.elgato.com/hc/en-us/articles/360045139191)
- [VB-Audio: VAIOs Extension Potato](https://shop.vb-audio.com/en/misc/39-vaios-potato-extension.html)
- [VB-Audio: Voicemeeter Potato](https://vb-audio.com/Voicemeeter/potato.htm)
