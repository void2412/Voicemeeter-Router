# Research: Hotkeys Page

Read on 2027-01-01 in Microsoft's documentation, in this repository, in `gpui-kit` 1.2.0 and in the user's MicTray. Measured on the user's
computer without pressing a key or opening a window.

## 1. How to learn about keys

- **Decision**: Raw input (`RegisterRawInputDevices` with `RIDEV_INPUTSINK`) on a thread of its own.
- **Findings**: It reports presses and releases also while another program is in front, takes nothing away from it, and does not slow
  it down. Microsoft recommends it instead of low-level hooks. MicTray uses it for the same purpose.
- **Alternatives considered**:

  | Way | Why not |
  |---|---|
  | `RegisterHotKey` | Takes the key away from the program in front, does not report the release, no mouse buttons |
  | Low-level hooks | Windows waits for them at every key and mouse movement of every program, and removes a slow one without telling |
  | Asking for the state of the keys all the time | Repeated reading, which the user has asked to avoid, and it misses short presses |

- **Mouse**: Raw input reports movements too. Measured with the real code on 2027-01-01 (test `what_a_movement_of_the_mouse_costs`): 3.5 µs for each, so
  0.35% of one core while a mouse reports 1000 movements in a second. Raw input is used for mouse buttons as well, and only while a hotkey has one or
  keys are being chosen. The movements were made by a script and moved nothing. A mouse with 2000 reports or more could go over 0.5% while it
  moves.

## 2. Releases that are missed

- **Finding**: `GetAsyncKeyState` returns 0, "not down", when the desktop is not the active one (locked, permission window) and when Windows
  keeps the program in front away from this one (more rights).
- **Decision**: While a chosen key is held, ask every 100 ms. "Not down" counts as released, but only as a guess: the key
  may still be held. So it mutes "Push to talk" and never unmutes what "Push to mute" has muted. This also corrects a key that would otherwise count
  as held for ever.
- **Alternatives considered**: Messages for locking, sleeping and a change of the program in front: three sources instead of one, and still no
  answer for other reasons.

## 3. Naming keys

- **Decision**: Windows' key codes, with fixed English names in the file and on the page: "Ctrl", "M", "F13", "Num 5", "Mouse 4". A code without a
  name is "Key 186" in the file; the page shows the character of the user's keyboard for it.
- **Consequence**: Left and right Ctrl, Shift and Alt are the same key. The keys of the number pad are other keys while Num Lock is off.
- **Alternatives considered**: Windows' own names (`GetKeyNameText`): in the user's language, so a file would not fit another computer.

## 4. Choosing keys

- **Finding**: GPUI reports keys to the page, but not F13 to F24 from every device, nor a single Ctrl. Raw input has them all.
- **Decision**: The thread that listens also records. Keys that are already down when it begins do not count, because the field may have been
  opened with Enter. The page swallows the keys meanwhile, so that Space presses no button.

## 5. Programs that run as administrator

- **Finding**: Windows keeps input of such programs away from programs with fewer rights ("UIPI"). Discord's own advice is to run Discord as
  administrator too.
- **Decision**: A second process with administrator rights that only watches keys, started by a task of the Task Scheduler.
- **Findings for it**:
  - A task with "highest privileges" starts without asking. The five of this kind that belong to the user on this computer may only be read
    by the user, not changed. Ours gets its rights explicitly: administrators everything, the user read and run.
  - Users can only read and run files in `Program Files`. So no program without administrator rights can put another file in place of the copy.
  - By default, tasks do not start on battery, end after 72 hours, and start only once. All three are switched off for this one.
  - Messages from a program with fewer rights are blocked, but a window can allow a single one (`ChangeWindowMessageFilterEx`). Messages in
    the other direction are not blocked.
  - The application may wait for the end of a process with more rights: tried with 29 processes on this computer, all allowed.
- **Alternatives considered**:

  | Way | Why not |
  |---|---|
  | The whole application as administrator | Asks at every start, cannot be in Windows' startup list, and gives the rights to everything it does |
  | `uiAccess` in the executable | Needs a certificate that Windows trusts, and an installation in `Program Files` |
  | A Windows service | Runs outside the user's desktop and sees no keys |
  | A named pipe instead of messages | More code, and needs its own access rules. Two numbers for each key are enough |

- **What remains**: Any program of the same user can ask the second process for keys, too, also while a program with administrator rights is in front.
  It learns nothing it could not learn otherwise while other programs are in front, and it gets no rights. Checking who asks does not help: a
  program of the user can change our application. Not at the lock screen or in Windows' permission window. The user should know this before
  switching it on.
- Every program of the user may end the second process, as it may end every program that runs as administrator (seen with 23 of them). The application
  then listens itself again, and held keys count as released.
- **Tried** on 2027-01-02 with the user: see Results in [quickstart.md](./quickstart.md), 16 and 17.

## 6. The last write before the end

- **Finding**: `Mixer` writes a new change in its next step, so one more step is enough. `cx.on_release` runs when the page's owner goes away with the
  window. That includes the application being told to quit: GPUI drops its windows then, and the test with `shutdown` confirms it.
- **Decision**: `cx.on_release` alone.

## 7. "Muted" for a cell

- **Finding**: Voicemeeter knows only on and off for a cell. `Mixer::set_cell` has "muted", which is off but visible, and forgets it at the end.
- **Decision**: For a hotkey everything that is not on is muted. Muting writes "muted", unmuting "on".
