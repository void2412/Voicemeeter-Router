# Research: Audio Flow Page

**Date**: 2026-12-30, on the user's computer (Windows 11, Voicemeeter Potato 3.1.3.4). Nothing was changed there.
What the Mixer page already settled is in [its research](../001-mixer-page/research.md) and is not repeated.

## 1. Drawing the lines

- **Decision**: Curves in a layer of their own over the page, as the sound bars of the Mixer page are. Sound is shown by
  dots that travel along the curve, 30 pictures a second, and only while a line carries sound.
- **Measured**: a release build drawing the worst case, 92 lines (20 sources, 64 sends, 8 outputs), in a window of
  1500 x 800, five variants at the same time for 5 seconds:

  | What is drawn | One processor core |
  |---|---|
  | Nothing, 50 pictures a second | 2.5% |
  | Still lines, 1 picture a second | 0.9% |
  | Lines and 4 dots each, 30 a second | 4.4% |
  | Lines and 4 dots each, 50 a second | 7.5% |
  | Moving dashes, 50 a second | 8.7% |

- **Alternatives considered**: Moving dashes: dearer, and harder to follow where lines cross. Drawing the page again for
  each picture: this is what made the Mixer page slow at first.
- **Limit**: measured without the rest of the page, with the graphics card. Without it, drawing costs several times more
  (see the Mixer page's research), so the finished page is measured again.
- **The finished page**, measured on 2026-12-30 with the graphics card, a release build of the preview with made-up sound:
  16 lines, 10 of them with sound, 1790 x 830: bars only 3.4%, bars and dots 5.6%, without animations 4.1%. Drawing the lines again with
  every movement of the bars cost another 4 to 5%, so they are kept until the page changes. With the user's own sound:
  tried by the user, no number recorded.
- **A full page** (T050), measured the same way on 2026-12-30: 26 applications and inputs, all 64 sends, sound on 7 of 8
  strips. Left alone 6.6%, the first list scrolled 60 times a second 45%, an application dragged across the page 40%. In
  8 seconds of each, no step took longer than 50 ms (SC-008).

## 2. Which lines exist

- **Decision**: Nothing new is stored. Lines are worked out from what the application already reads:

  | Line | From |
  |---|---|
  | Application to strip | `Sources::strips_of`, as on the Mixer page |
  | Microphone to strip | the strip's input device in Voicemeeter |
  | ASIO input to strip | `patch.asio`, only if the strip has no input device and A1 uses ASIO |
  | Strip to bus | the send |
  | Bus to device | the bus's output device in Voicemeeter |

- **Rationale**: Both pages then agree by construction (FR-020).

## 3. Whether a line carries sound

- **Decision**: A line moves if its sound was above -60 dB in the last 0.3 seconds, after the mutes in front of it:

  | Line | Measured by |
  |---|---|
  | Application, microphone | Windows' peak for it, times its volume, unless muted |
  | ASIO input; a microphone that Windows does not measure (KS) | the strip's level before its fader |
  | Strip to bus | the strip's level plus its level in that bus, unless muted |
  | Bus to device | the bus's level, unless muted |

- **Rationale**: The bars of the Mixer page fall slowly on purpose, 40 dB a second. From 0 dB they would keep a line moving
  for 1.5 seconds; SC-007 allows half a second. So the value before that smoothing is used.
- **Limit**: Voicemeeter does not measure a single ASIO input. If an application plays into the same strip, the line of
  a silent ASIO input moves too.

## 4. Volume of output devices

- **Decision**: `IAudioEndpointVolume`, the documented interface already used for microphones, also for playback devices.
  The Windows device is found by its name, as microphones are; MME cuts names off after 31 characters.
- **ASIO and KS**: shown as unavailable, with a pointer to the bus next to it. ASIO passes by the Windows volume. KS talks to
  the driver directly, so the Windows volume may have no effect; a slider that may not work is not allowed (FR-030).
  The Mixer page still shows one for a KS microphone. It gets the same rule, because both pages must agree (FR-020).
- **Notification**: tested on 2026-12-30 with an unused virtual playback device, lowered by 1% and restored three times. The
  notifications already used (`IMMNotificationClient`) did not report it once. With `IAudioEndpointVolumeCallback`
  registered for each device, every change was reported in about 1 ms. It is used for playback devices and microphones
  (`live_output_volume_is_noticed` in `src/programs.rs`).
- **Alternatives considered**: Moving the bus instead: two sliders for one value.

## 5. Which microphones are listed

- **Decision**: Those a strip uses and those the user added, each by name and kind (WDM, KS, MME). The kind is shown if the same
  name is there twice. Voicemeeter's own outputs are not offered (FR-003).
- **Rationale**: The user asked to add devices with the window of the Mixer page, which lists them by kind. Voicemeeter has
  the same device up to three times, and each is another route.

## 6. A microphone and an application on one hardware strip

- **Result**: Both are heard. Tested by the user in Voicemeeter Potato on 2026-12-30.
- **Why it was tested**: The manual (page 57) says that the VAIO extension makes VAIO 1-5 usable by the physical inputs, but not
  that both are heard together. VB-Audio says so for Banana (February 2024).

## 7. Settings

- **Decision**: `strip` of an application becomes optional, because "Add application or device" puts one on the page without a route.
  Input and output devices the user added are two lists of name and kind. An added ASIO input is its number.
- **Alternatives considered**: A second list of applications for this page: the two pages would disagree.

## 8. Keyboard

- **Decision**: Each item has a small connector on its right edge. Enter or a click on it opens a list of the next section with
  a check mark at each connected item. Choosing one makes or removes the route. An item can also be dragged by it.
- **Rationale**: One list covers making, moving and removing (FR-019), and needs no separate way of moving a line by keys.
  The name cannot do it: a click there opens the window for renaming, as the user asked.

## 9. Windows shared with the Mixer page

- **Decision**: The Audio Flow page asks the Mixer page to open them. It already keeps every open window by strip or bus and kind,
  so a second opening from either page brings the first one to the front (FR-004b).
- **The window for adding** gets a third way of working, without a strip: it only changes the settings. Its rows then show
  whether something is on the page, and a device in use cannot be switched off.
- **Alternatives considered**: Windows of its own for this page: the same window could be open twice with different content.

## Sources

- [VB-Audio: Voicemeeter Potato user manual 3.1.3.4, December 2026](https://vb-audio.com/Voicemeeter/VoicemeeterPotato_UserManual.pdf)
- [Voicemeeter: Updates February 2024](https://voicemeeter.com/voicemeeter-updates-february-2024/)
- [VB-Audio: VAIOs Extension Potato](https://shop.vb-audio.com/en/misc/39-vaios-potato-extension.html)
- [Microsoft: IAudioEndpointVolume](https://learn.microsoft.com/en-us/windows/win32/api/endpointvolume/nn-endpointvolume-iaudioendpointvolume)
