# To Do

What comes after the work in progress, in order. Each item gets its own specification before it is built.

**Now**: the Mic Tray page ([spec 007](../specs/007-mic-tray-page/spec.md)) is built and reviewed. Everything asked for after Sound Fx is then
done: the system tray ([spec 004](../specs/004-system-tray/spec.md)), the settings window ([spec 005](../specs/005-settings-window/spec.md)), hotkeys
([spec 006](../specs/006-hotkeys-page/spec.md)) and mic trays. Some of their manual checks are open, see below.

## High priority: directly after Sound Fx

Asked for by the user on 2026-12-30. The numbers are theirs.

1. **System tray**: the application has an icon in the system tray. Done, [spec 004](../specs/004-system-tray/spec.md).
2. **MicTray**: microphone icons in the tray in place of MicTray, the user's own small program. Done, together with item 5,
   [spec 007](../specs/007-mic-tray-page/spec.md). Nothing was taken over from MicTray, which the user deletes (2027-01-01).
3. **Hotkeys**: global hotkeys, with a page of their own, also over programs that run as administrator. Done,
   [spec 006](../specs/006-hotkeys-page/spec.md).
4. **Settings window**. Also shows "Start with Windows" and what the window's × does: hide in the tray or exit (user, 2026-12-30), and
   hardware acceleration. Switches instead of tick boxes (user, 2027-01-01). Done,
   [spec 005](../specs/005-settings-window/spec.md).
5. **Mic tray page**: several mic trays instead of one, each with the strips, buses and cells the user chooses for it. Done, see item 2.

## Low priority: open checks of the mic trays

Steps and expected results: [quickstart of spec 007](../specs/007-mic-tray-page/quickstart.md); tasks T019 and T040.

- [ ] Processor use with three overlays over the visible taskbar: 0.43% of one core was measured while a game covered it, the limit is 0.5% (step 17)
- [ ] Drag an icon to another place beside the clock (step 2); mute by hand in Voicemeeter (step 3)
- [ ] Mute with a hotkey while the menu is open, then choose "Mute" (step 6)
- [ ] Restart Windows Explorer in the Task Manager (step 14); the tray checks of spec 004 once more (step 16)
- [ ] 100 presses of a hotkey by a script (step 18). 108 changes by clicks were all right
- [ ] Icon and overlay beside pictures of those of MicTray (step 19)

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

## Open checks of the hotkeys

Only "Toggle mute" with one key was tried with real keys. Steps and expected results: [quickstart of spec 006](../specs/006-hotkeys-page/quickstart.md);
tasks T026 and T034. Not during a call, because the microphone opens and closes.

- [ ] "Push to talk": hold and release, also over a program that runs as administrator, and with the lock screen (steps 6, 7, 14)
- [ ] Hold it and end the application (step 9); bring the Task Manager to the front with the switch off (step 8)
- [ ] "Push to mute", a cell, several keys, a mouse button, both page actions (steps 3 to 5, 11, 12)
- [ ] Answer No in Windows' permission window (step 13); start the application again, sign out and in (step 15)
- [ ] 100 presses by a script (step 10); processor use (step 19)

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
