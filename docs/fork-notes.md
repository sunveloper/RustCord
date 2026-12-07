# Fork notes (sunveloper branch)

Local notes for the `sunveloper` branch. Not upstream.

## Components V2 action row shifts left after scroll (UNTESTED FIX)

- Symptom: Components V2 bot message (container kind 17 with text kind 10 + action row kind 1 holding a select menu kind 3), Default chat mode. After scrolling up past it, the body draws left over the sidebar (clip starts x=375, body at x=144).
- Evidence (debug log, msg 1579155852298952805): container text at x=467..1031 is normal; the kind 1 action row ui reports `max_rect` x=144..1031, y from the container top; the select box and following text inherit x=144. Rows above (`message_row`, `row_vertical`) are normal (x=375/447).
- Suspected cause (unconfirmed): `ui.horizontal_wrapped` in `ui/embeds.rs` `component_ui` kind 1 (egui 0.29.1 main_wrap layout) lets the child ui wrap back to the left of a wider rect when its content (select box 400 px) exceeds the column.
- Attempted fix: now in `apps/rustcord/src/ui/embeds.rs` kind 1 on this branch (installed build), still NOT verified against a real repro (repro thread deleted); the dbg-layout worktree was removed. Kind 1 wrapped in `allocate_ui_with_layout(vec2(w, 0.0), Layout::top_down(Align::Min), ..)` with `set_max_width(w)`.
- Status: committed in `9ab402d`, NOT verified (repro thread deleted). Verify by scrolling past a V2 message with a select menu inside a container. The `dbg_*` logging was removed with the `dbg-layout` worktree; re-add `max_rect` logs per layer to diagnose again.

## Thread order in sidebar

- `store.rs` `channel_rows`: joined threads sorted by id (creation) newest first, matches Discord.
- Owner confirmed in the installed build (`9ab402d`): thread `1579164924679028828` sits above `1578991285497241622`.

## Workflow

- Remotes: `origin` = sunveloper/RustCord (fork), `upstream` = VRonGitHub/RustCord. Upstream squash-merges; `sunveloper` carries merge commits.
- Update: in `C:/1/_Rust/RustCord` (main) `git fetch --all`, `git merge --ff-only upstream/main`, then in the `sunveloper` worktree `git merge --no-ff main`. 2026-12-07 merge (`43d2c28`) of upstream up to `3f4a5eb` had no conflicts; `cargo check -p rustcord` passed.
- Build: PATH needs `/c/Program Files/CMake/bin`; `build-installer.cmd`; install with `RustCordSetup-<ver>.exe --silent --no-launch` (`/S` hangs). Remove `target/*/build/libopus_sys*` if CMake fails.
- Debug builds: use a throwaway worktree, never commit its logging.

## Thread right-click menu

- Fork-only addition; upstream has no thread menu.
- Items: Mute Thread / Unmute Thread, Notification Settings (default label "Use Channel Default"), Delete Thread (danger; only with MANAGE_THREADS or thread owner), Copy Thread ID. Nothing else.
- `ui/sidebar.rs`: `ChannelRow::Thread` arm sets `channel_menu` on `secondary_clicked()`. `ui/channel_menu.rs`: `thread_menu_rows`, `thread_can_delete` (unit test). Delete reuses `ChannelAct::Delete` (`ui/server.rs` `ServerDialog::DeleteChannel` shows title/button "Delete Thread" and the plain thread name, no `#`, when the target is a thread).
- Works without joined state (`member` null).
- NOT manually verified in the app.

## Device names in the voice menu

- Fork-only tweak; a merge from upstream may conflict on these lines.
- `ui/voice_menu.rs`: `device_subtitle` returns `Default – <name>` (new `default_subtitle`, unit test `default_subtitle_tests`) instead of the literal `Default` when no device is pinned; name from `voice_ui.devices.default_input/default_output`, falls back to `Default` while the list is unloaded.
- Input/output submenu radio list uses `c.label` for every row (`System Default – <name>` from `VoiceUi::device_choices`). `radio_row` clips the text at the radio and shows the full label on hover.
- Settings -> Voice already showed names (`VoiceUi::device_label`), unchanged.
- NOT verified in the app.

## Spellcheck default off

- Fork-only; upstream default is `true`, so a merge from main may conflict on that line.
- `features.rs` `LocalPrefs::default`: `spellcheck: false`. `spellcheck.rs` `ENABLED` initial value `false` (no red underlines before prefs load).
- `LocalPrefs` is `#[serde(default)]`: a missing key follows the new default (fresh profiles); a saved `spellcheck=true` stays true.
- Toggle: Settings -> Appearance -> Chat Box -> Spellcheck (`ui/settings.rs` `appearance_tab`), or right-click the message box -> Spellcheck. The earlier note "Text & Images" was wrong (corrected). Owner confirmed turning it off removes the red underline; a saved `spellcheck=true` in prefs.json beats the new default, so an existing profile must switch it off once.
