# Research: Mic Tray Page

Read on 2027-01-02 in the source of the user's MicTray 1.2.0, in this repository and in `gpui-kit` 1.2.0. Measured on the user's computer without
playing a sound.

## 1. Where icons, menus and overlays run

- **Decision**: Icons and menus on the thread of the existing tray icon. Overlays on a thread of their own, which never talks to the taskbar.
- **Rationale**: It already survives a restarted taskbar and takes its icon away at the end. A call for an icon waits for the
  taskbar, for seconds if it does not answer ([Geoff Chappell](https://www.geoffchappell.com/studies/windows/shell/shell32/api/shlnot/notifyicon.htm); not measured here). An overlay on the same thread
  would go on saying muted meanwhile, over a game, where nothing else is seen.
- **Alternatives considered**: A second thread for the icons of mic trays: the same code for the taskbar twice. All on one thread, as in MicTray: the delay above.

## 2. The overlay's window

- **Decision**: A layered window of Windows, as in MicTray. This departs from the constitution's "GPUI for its windows" ([plan](./plan.md#complexity-tracking)).
- **Found in GPUI** (`gpui_platform_windows` 0.3.0): `WindowKind::PopUp` is always on top and has no taskbar button. It answers Windows that a click activates it (`events.rs`, line 97), which
  would take the keyboard from the program in front. On each refresh of the screen it marks every window as to be drawn again, whether something has changed or not (`platform.rs`,
  `begin_vsync_thread`).
- **Measured** on the user's computer (two screens with 120 Hz) with pop-ups of 154 by 40 that are empty, transparent and have one pixel on the screen. One more GPUI window was hidden, as the
  application's is. Release version, processor cycles of the whole program, 5 seconds each, in turns:

  | Pop-ups shown | One processor core | Redraws asked for each second |
  |---|---|---|
  | None | 0.49% to 0.59% | 0 |
  | 1 | 1.18% | 120 |
  | 3 | 1.58% to 1.66% | 360 |
  | 3, with these redraws caught before GPUI sees them | 1.62% to 1.64% | 360 |

  So one overlay costs about 0.6% more and three about 1.1% more while nothing changes. SC-006 allows 0.5% for everything that three mic trays need.

  Both kinds in one later run, twice each, three windows, as the difference to none:

  | Three overlays | One processor core more |
  |---|---|
  | Layered windows, each drawn once | 0.04% and 0.10% |
  | The same, each raised every 450 ms as over the taskbar | 0.35% and 0.50% |
  | GPUI | 1.17% and 1.32% |

  Raising is the only dear part. So it happens only if the taskbar is above the overlay at that moment, and not because the time has come.
- **Chosen by the user** on 2027-01-02, with these numbers: the plain Windows window.
- **Alternatives considered**:
  - GPUI with its window procedure replaced, so that a click does not activate it: that answer works. It does not change the cost, and catching the redraws does not either, because the cost is in
    asking for them. That part of GPUI cannot be switched off from outside.
  - A changed copy of `gpui_platform_windows` in `vendor/`: it would have to be carried along with every new GPUI, for one small picture.
  - A higher limit in SC-006: the computer would work for it all day, for something that does not move.

## 3. Drawing

- **Decision**: MicTray's drawing code with `tiny-skia` for symbols and overlay, `image` for the user's pictures, and Windows itself (GDI) for the text.
- **Rationale**: SC-001 wants the same look. Both libraries are in `Cargo.lock` already, in these versions, through GPUI. Windows finds a font for every
  script; MicTray reads one font file, which has no Chinese or Japanese letters, and names of strips can have them.
- **Alternatives considered**: `ab_glyph` as in MicTray: a new library, and one font only.

## 4. Playing sounds

- **Decision**: Windows' audio interface (WASAPI, shared mode, with conversion by Windows). No library for WAV files.
- **Measured** on the default output, streams opened and never started:

  | Format | Opens | Time |
  |---|---|---|
  | 16 bit, 44100 Hz, stereo (Discord's sounds) | Yes | 21 ms the first time |
  | 8, 24 and 32 bit, 32 bit float, mono, 8000 to 192000 Hz | Yes | 8 to 10 ms |
  | 6 channels | No | - |
  | Compressed (ADPCM) | No | - |

  Asking for the default device takes 3 ms.
- **Consequence**: Mono and stereo, PCM and float, as in MicTray. Opening the output for each sound is fast enough for SC-002.
- **Alternatives considered**: `PlaySound` of Windows: no choice of the device. Keeping the output open and looking every 2 seconds where Windows
  wants it, as MicTray does: repeated reading without need.
- **Windows' volume mixer**: Windows gives a program its own default device when the user has chosen one for it, so "the default device" is the right question.

## 5. What is reported and what is asked for

- **Finding**: `Mixer::strip(i).mute` shows a change as soon as it was asked for, and goes back if Voicemeeter does not confirm it within half a second.
  That is right for a button under the mouse and wrong for FR-008.
- **Decision**: A new question to `Mixer` that leaves pending changes out. The pages stay as they are.

## 6. Sounds at the start

- **Finding**: MicTray plays a sound only when it knew the opposite state before, so a start is silent. Here "Push to talk" mutes right after connecting,
  which would be heard.
- **Decision**: The first state to compare with is taken when nothing is pending for the targets any more, which includes that mute. Every change after that is heard.
- **Alternatives considered**: No sound in the first second: a press of the "Push to talk" key in it would be silent.

## 7. Clicks and keys on the icon

- **Finding**: With the version of the tray messages used here, Windows sends one message for a selection with the mouse, and another for the keyboard. For Enter, other
  programs report getting it twice. Microsoft says that Enter after pointing with the mouse sends the message of the mouse.
- **Decision**: Enter and Space open the menu, which has "Mute" or "Unmute" first. A second message while it is open does nothing. So a doubled message cannot open the microphone, and no
  time limit is needed that could swallow a real press.
- **Which is a click**: Windows also passes on the mouse's own messages. `NIN_SELECT` is a click only if the message directly before it from the same icon was the release of the left button
  (`WM_LBUTTONUP`). Every other `NIN_SELECT`, and every `NIN_KEYSELECT`, opens the menu. The release alone is no click, because dragging the icon to another place also ends with it. If Windows
  sends them in another order than expected, a click opens the menu, which is seen at once and mutes and unmutes nothing.
- **Alternatives considered**: Keys toggle, and a second one within 200 ms is dropped: that may be the press that mutes again.
- **Open**: The order of these messages, and whether a double-click arrives as two clicks. The first manual check writes down the messages for a click, a double-click, dragging, the keys, and Enter
  after pointing with the mouse, before anything else is built on it.
- **What a click is about**: what the icon showed when the button was released, also if the picture changes before `NIN_SELECT` comes. Known limit: if the user lets go while Windows is just taking
  a new picture, both messages are handled after it and carry the new state. The user could not tell this from a change just before the click either.
- **Who sent it**: With this version the number of the icon is in the upper half of `lParam` and the message in the lower one. The version must be set after each time an icon is added; the answer
  of Windows has to be looked at, because without the version the number is somewhere else.

## 8. Dialogs for colours and files

- **Decision**: Windows' colour dialog on a thread of its own, and GPUI's question for a file, which shows Windows' dialog. The same for menu and window.
- **Alternatives considered**: The colour chooser of `gpui-component` in the window: the menu would need another one.

## 9. Code from MicTray

MicTray is the user's own program, and the user asked to have it taken over. Its source names no licence and no other author. That request of 2026-12-30 and 2027-01-02, by the owner of both programs, is the
permission to use its code here under whatever terms this project has. `src/mic_art.rs` says at its top which parts come from
MicTray 1.2.0. Its two sounds are Discord's and are not taken over.

## 10. Chosen files

- **Decision**: A copy is made with "create new", which fails if the name is taken, and the next number is tried. Copies are never deleted.
- **Rationale**: Nothing in that folder can then be overwritten or lost, whoever put it there, also with two dialogs at once, with names in other letter cases, and with a folder that is a link to
  another one. A picture has a few kilobytes, and sounds are changed rarely.
- **Alternatives considered**: Deleting copies that no entry uses: the application cannot know whether the user put a file there or uses it in a copy of the settings.
