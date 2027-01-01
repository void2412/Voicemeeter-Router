# To Do

What comes after the work in progress, in order. Each item gets its own specification before it is built.

**Now**: hotkeys (item 3, [spec 006](../specs/006-hotkeys-page/spec.md)) are built, except over programs that run as administrator; the check with real keys is open. The settings window ([spec 005](../specs/005-settings-window/spec.md)), the system tray
([spec 004](../specs/004-system-tray/spec.md)) and the Sound Fx page ([spec 003](../specs/003-sound-fx-page/spec.md)) are built; some of their
manual checks are open.

## High priority: directly after Sound Fx

Asked for by the user on 2026-12-30. The numbers are theirs.

1. **System tray**: the application has an icon in the system tray. Done, [spec 004](../specs/004-system-tray/spec.md).
2. **MicTray**: take over MicTray, the user's own small Rust program that mutes one Voicemeeter strip from the tray.
   - Keep all of its settings (listed below), except its hotkey, which moves to the hotkey page.
   - A right-click on a mic's tray icon shows the same menu as today. The same settings can also be changed on a page in the
     application (item 5).
3. **Hotkeys**: global hotkeys, with a page of their own.
4. **Settings window**. Also shows "Start with Windows" and what the window's × does: hide in the tray or exit (user, 2026-12-30), and
   hardware acceleration. Switches instead of tick boxes (user, 2027-01-01). Done,
   [spec 005](../specs/005-settings-window/spec.md).
5. **Mic tray page**: several mic trays instead of one, each watching the strip the user chooses for it.

Suggested order, because each step uses the one before: 3, then 2 and 5 together.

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
| Start with Windows | On/off | Tray menu and settings window ([spec 005](../specs/005-settings-window/spec.md)), done |

To settle in the specification:

- MicTray keeps its settings in a file of its own. This application has one settings file (constitution, Principle IV), so
  they must move there. Should the existing ones be taken over once?
- The default sounds belong to Discord. That is for the user's own use, while the repository is private. Replace them before
  the repository or the application is given to others.
- MicTray and this application must not both react to the same hotkey while both are running.
- What closing the window does once there is a tray icon: decided in spec 004, it hides the window.

## Low priority: open checks of the system tray

The user does these later (2027-01-01). Steps and expected results: [quickstart of spec 004](../specs/004-system-tray/quickstart.md);
tasks T013, T021 and T031.

- [ ] Sign out and in with "Start with Windows" on: only the icon, no window (step 9)
- [ ] Switch "Start with Windows" off in the Task Manager and in the menu (steps 10 and 11)
- [ ] Click the icon while a full-screen game is in front (risk 4 of the plan)
- [ ] Rename a strip in Voicemeeter while the window is hidden (step 4)
- [ ] Start the application again while it is hidden (step 14)
- [ ] Open the window after its screen was switched off (step 16)
- [ ] Use the menu with the keyboard (step 15)
- [ ] Hide with Alt+F4 and with "Close window" on the taskbar (step 3)
- [ ] Open it from minimised, and hidden while maximised (step 2); hide and open it 20 times (step 5)
- [ ] Press × with unsaved changes on the Sound Fx page: they are still there afterwards (step 12)

## Low priority: open checks of the settings window

Put off by the user on 2027-01-01. Steps and expected results: [quickstart of spec 005](../specs/005-settings-window/quickstart.md); task T019.
They change Windows' list of startup apps; at the end "Start with Windows" is on again.

- [ ] Change "Start with Windows" in the tray menu and with the switch: both always show the same (step 2)
- [ ] Switch it off in the Task Manager, click on the settings window: the switch is off (step 3)
- [ ] Change it with Tab and Space, close the window with Escape (step 4)
- [ ] Switch "Keep running in the tray" off and click ×: no notification comes (step 5)

## Later: Steam under every strip

Steam opens a connection on every playback device, so it is listed under every strip and has a line to each. Known to the user, who wants to
deal with it later (2027-01-01).

## Low priority: the Mixer page and screen readers

On 2027-01-01 Windows' accessibility interface showed only the title bar and side bar while the Mixer page was open, but everything on
the Sound Fx page. The cause is not known yet. Audio Flow was not looked at.

## Later

- Audio Map page: `TODO(AUDIO_MAP)`, needs a picture or description from the user.
- Own words for "Strip" and "Bus", and the final check of the Mixer page: T034-T039 in
  [tasks of spec 001](../specs/001-mixer-page/tasks.md). Postponed by the user.
- Voicemeeter Banana and Standard: `TODO(VOICEMEETER_EDITIONS)` in the constitution.
- Find the cause of single pauses of 50 to 97 ms between two steps, seen in one log from real use.
