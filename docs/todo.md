# To Do

What comes after the work in progress, in order. Each item gets its own specification before it is built.

**Now**: Sound Fx page ([spec 003](../specs/003-sound-fx-page/spec.md)), built and in its final checks.

## High priority: directly after Sound Fx

Asked for by the user on 2026-12-30. The numbers are theirs.

1. **System tray**: the application has an icon in the system tray.
2. **MicTray**: take over MicTray, the user's own small Rust program that mutes one Voicemeeter strip from the tray.
   - Keep all of its settings (listed below), except its hotkey, which moves to the hotkey page.
   - A right-click on a mic's tray icon shows the same menu as today. The same settings can also be changed on a page in the
     application (item 5).
3. **Hotkeys**: global hotkeys, with a page of their own.
4. **Settings window**.
5. **Mic tray page**: several mic trays instead of one, each watching the strip the user chooses for it.

Suggested order, because each step uses the one before: 4 and 1, then 3, then 2 and 5 together.

### What MicTray has today

From its source, version 1.2.0. "Keep all" means every row.

| Setting or function | Today | Goes to |
|---|---|---|
| Mute and unmute, with the state from Voicemeeter | `Strip[0]` only | Tray menu, for the chosen strip |
| Icon for muted and for unmuted | Ready-made colours, own colour, or an image (PNG, ICO, JPEG, BMP) | Tray menu and page |
| Question mark | Shown while the state is not known | Stays |
| Overlay | Shows the state on the screen. On/off, drag to move, size 60-300%, "Bring overlay here", reset | Tray menu and page |
| Sounds | On/off, played after a confirmed change; "Test sounds"; Discord's sounds, or own WAV files | Tray menu and page. Discord's stay the default, with a choice of own files (user, 2026-12-30) |
| Output of the sounds | Windows volume mixer, or a chosen device | Tray menu and page |
| Hotkey | One key, also with Ctrl, Alt or Shift; recorder; default F22 | Hotkey page |
| Game hotkey support | On/off, for F13-F24 (mouse buttons too); counts the presses it saw | Hotkey page |
| Start with Windows | On/off | To decide: settings window or tray menu |

To settle in the specification:

- MicTray keeps its settings in a file of its own. This application has one settings file (constitution, Principle IV), so
  they must move there. Should the existing ones be taken over once?
- The default sounds belong to Discord. That is for the user's own use, while the repository is private. Replace them before
  the repository or the application is given to others.
- MicTray and this application must not both react to the same hotkey while both are running.
- What closing the window does once there is a tray icon: close the application or keep it in the tray?

## Later

- Audio Map page: `TODO(AUDIO_MAP)`, needs a picture or description from the user.
- Own words for "Strip" and "Bus", and the final check of the Mixer page: T034-T039 in
  [tasks of spec 001](../specs/001-mixer-page/tasks.md). Postponed by the user.
- Voicemeeter Banana and Standard: `TODO(VOICEMEETER_EDITIONS)` in the constitution.
- Find the cause of single pauses of 50 to 97 ms between two steps, seen in one log from real use.
