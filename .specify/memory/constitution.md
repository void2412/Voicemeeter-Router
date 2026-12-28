# Voicemeeter-Router Constitution

## Core Principles

### I. Protect Ears and Speakers (NON-NEGOTIABLE)

- Gain limits follow Voicemeeter's own settings: every gain write (`Strip[i].Gain`,
  `Strip[i].GainLayer[j]`, `Bus[i].Gain`) MUST be clamped by the application to Voicemeeter's
  documented range of -60 dB to +12 dB. A user-configured ceiling below +12 dB MAY tighten it.
- The application MUST clamp before writing and MUST NOT rely on Voicemeeter to reject
  out-of-range values.
- A routing change MUST NOT unmute an output at a higher level than it had before the change.
- Gain changes larger than 6 dB MUST be applied as a fade using the Remote API's `FadeTo`
  (time 0 to 120000 ms), not a single jump.

Rationale: a wrong routing or gain value reaches real speakers and headphones instantly; the
cost of one bad write is physical, not just a bug report. The range matches what Voicemeeter's
own sliders allow (Voicemeeter Remote API documentation, VB-Audio, Sep 2026). The API document
does not state that out-of-range writes are clamped, and users have reported scripted bus gain
increments going past +12 dB, so the application enforces the range itself.

### II. Voicemeeter Is the Core, the App Is a Control Surface

- Voicemeeter is the audio engine and the single source of truth for its state; the Windows
  audio system is the source of truth for per-app volume and device assignment. The
  application is a UI wrapper for both and MUST NOT mix, process or route audio itself.
- The application MUST NOT keep its own authoritative copy of mixer state. It MUST read state
  from Voicemeeter and Windows and reflect changes made elsewhere (Voicemeeter's own window,
  the Windows volume mixer, macro buttons, other remotes).
- If a write fails, the application MUST show the error and re-read the affected state rather
  than assume the write took effect.
- If Voicemeeter is not running or `VoicemeeterRemote64.dll` cannot be loaded, the application
  MUST show a clear disconnected state and MUST NOT write anything.

Rationale: Voicemeeter already owns routing, mixing and its own persistence; a second copy of
that state in the app can only drift. Keeping the app a thin control surface keeps
Voicemeeter's own UI and the app consistent, whichever one the user touches.

### III. Thin Wrapper Over the Remote API

- The application (every component that reads or writes Voicemeeter state) MUST communicate
  with Voicemeeter through the Voicemeeter Remote API (`VoicemeeterRemote64.dll`) and MUST NOT use
  any other channel: no UI automation, keystroke or MIDI emulation, editing Voicemeeter's
  settings files, VBAN-Text, or process-memory access.
- Code MUST use Voicemeeter's own parameter names (`Strip[0].A1`, `Bus[1].Mute`, ...) directly.
- An abstraction layer over the Remote API MAY be added only when two or more features need it,
  and the plan MUST justify it in Complexity Tracking.

Rationale: the Remote API is Voicemeeter's supported, documented control interface; other
channels bypass its validation and break silently between Voicemeeter versions. Voicemeeter's
names are documented and stable; a custom vocabulary adds translation bugs and hides what is
actually being written.

### IV. Configuration Is a Plain File

- The application's own settings (presets, channel and mix layout, app-to-channel assignments,
  UI preferences) MUST live in one human-editable text file (JSON, TOML or YAML) that can be
  versioned in git. Live mixer state stays in Voicemeeter and Windows (Principle II).
- The application MUST NOT keep hidden state (registry keys, databases, caches) that changes behavior.
- Invalid configuration MUST be rejected at load time with the offending key named.

Rationale: users debug the app's behavior by reading its config; anything outside it is
invisible.

### V. Testable Without Audio Hardware

- All calls into `VoicemeeterRemote64.dll`, and all calls into the Windows audio APIs, MUST go
  through one small interface each so the application logic can run against fakes.
- Every routing rule and every clamp in Principle I MUST have an automated test against the fake.
- Behavior that needs a real Voicemeeter instance MUST be listed in a manual smoke-test checklist.

Rationale: CI and contributors usually have no Voicemeeter install; logic must be verifiable
anyway.

### VI. Simple and Observable

- The application MUST ship as a single executable.
- Third-party libraries MAY be added when needed. For each new direct dependency, the plan or
  change description MUST identify the requirement it meets and explain why existing code or
  platform facilities are insufficient.
- Every parameter write MUST be logged at info level as `parameter: old → new`.

Rationale: when audio goes to the wrong place, the log is the first and often only evidence.

## Technical Constraints

- Product scope: a control surface for Voicemeeter and the Windows volume mixer, inspired by the
  channel-and-mix model of Elgato Wave Link. Voicemeeter remains the audio engine (Principle II).
- Platform: Windows only (the Voicemeeter Remote API is Windows-only).
- Windows mixer control (per-app volume, mute and output device) MUST use the Windows audio
  APIs. Any undocumented Windows interface MUST be isolated in one module and justified in the
  plan, since Windows updates may change or remove it.
- Supported Voicemeeter editions: the initial release supports Voicemeeter Potato only.
  TODO(VOICEMEETER_EDITIONS): add support for Banana and Standard in a later release. Strip/bus
  counts differ per edition and MUST be validated against the running edition.
- Implementation language: Rust (stable toolchain).
- User interface: the application MUST use GPUI (a UI library for Rust) for its windows and
  interactive controls; no other GUI toolkit MAY be used for them.

## Development Workflow

- Research is allowed: contributors and agents MAY research APIs (including the Voicemeeter
  Remote API), libraries and reference applications to inform specs, plans and implementation.
  Code copied from a reference application MUST have a license compatible with this project and
  MUST be attributed in the change.
- Agent delegation: contributors MAY use agents and subagents. When delegation is available and
  the expected benefit outweighs coordination costs, the lead agent MUST delegate work. Good
  candidates are long-running tasks, work that can proceed alongside the main task, and batches
  of short, independent checks where only the results are needed. The lead agent MUST give each
  agent a clear scope and expected result, run independent assignments in parallel where
  practical, and verify the combined result. Tasks that depend on earlier results MUST wait for
  those results.
- Features follow the Spec Kit flow: `/speckit-specify` → `/speckit-plan` → `/speckit-tasks` →
  `/speckit-implement`. Every plan MUST pass the Constitution Check before implementation.
- Knowledge graph upkeep: after any change set that adds, edits or deletes code or docs (each
  `/speckit-implement` run, constitution amendment, or manual edit session), the graphify graph
  MUST be refreshed with `/graphify . --update` so `graphify-out/` reflects the working tree.
  `graphify-out/` stays local and gitignored; it is never committed.
- Code knowledge comes from the graph: questions about the codebase (where something lives,
  what calls what, how parts connect, architecture) MUST be answered from the graphify graph
  first (`/graphify query`, `/graphify path`, `/graphify explain`, or `GRAPH_REPORT.md`).
  Direct file search and reads are used to confirm details or when the graph has no answer.
  If `graphify-out/` is missing, build it with `/graphify .` before relying on it.
- Changes that touch gain, mute or routing writes MUST include the tests required by
  Principles I and V in the same change.

## Governance

- This constitution supersedes other project practices; conflicts are resolved in its favor.
- Amendments are made with `/speckit-constitution`, MUST update this file's version line, and
  MUST state the reason in the commit message.
- Versioning follows semantic versioning: MAJOR for removing or redefining a principle, MINOR
  for adding a principle or section or materially expanding guidance, PATCH for wording fixes.
- A plan that violates a principle MUST record the justification in its Complexity Tracking
  section; unjustified violations block implementation.
- `/speckit-analyze` findings that conflict with this constitution are CRITICAL by definition.

**Version**: 2.1.0 | **Ratified**: 2026-12-28 | **Last Amended**: 2026-12-28
