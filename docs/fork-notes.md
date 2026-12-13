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
- Update (current, 2026-12-13): everything happens in `C:/1/_Rust/RustCord` on `sunveloper`; no separate checkout or worktree (see "Checkout layout" below). `git fetch --all --prune` → check what is new: `git log --oneline -1 main origin/main upstream/main` and `git rev-list --count sunveloper..upstream/main`. `origin/main` is the fork's own `main` and carries nothing newer (`0` commits ahead on 2026-12-13): **`upstream/main` is the source of upstream code**. Fast-forward the local `main` without checking it out: `git fetch upstream main:main` (works only as a fast-forward). Then on `sunveloper`: `git merge --no-ff upstream/main`, resolve, `cargo check -p rustcord`, commit, `git push origin sunveloper`. A merge commit is the fork's convention (`sunveloper` carries them; upstream squash-merges).
- Merge history: 2026-12-07 (`43d2c28`) of upstream up to `3f4a5eb`: no conflicts, `cargo check -p rustcord` passed. 2026-12-10: `upstream/main` (`7fa54a5`, 0.4.47) was already contained in `sunveloper` (`git merge-base --is-ancestor upstream/main sunveloper`): check this before merging. 2026-12-13: `upstream/main` `23e65b9` (0.4.48), 88 commits, 238 files, +53148/−5222, merge commit `3b16de7` pushed.
- Merge gotcha (2026-12-13): the automatic merge can duplicate a whole item in a file that has **no** conflict markers. This merge left two `Store::member_list_channel` definitions in `apps/rustcord/src/store.rs:1907` and `:1927` (fork's and upstream's copies). `cargo check -p rustcord` names it; delete the duplicate and say which body was kept (the fork's, with upstream's doc fact folded in). After any big merge: `cargo check`, then `grep -c 'fn <name>' <file>` on anything the check complains about, and re-check for helpers orphaned by the resolution (this merge deleted `BRAND_HOVER` in `ui/embeds.rs` and `device_subtitle`/`default_subtitle` in `ui/voice_menu.rs` because upstream now does the same job).
- 2026-12-13 conflict resolution (9 files, 15 hunks) rule: keep every fork feature below, adopt upstream's newer code, port a fork behaviour onto upstream's code when upstream dropped it (`app.rs` `start_minimized` = `--minimized` OR `autostart::started_minimized()`; `show_window` `pub(crate)` + `op=show_window` log; `chat.rs` RTL selection slot + `composer_scroll`; `members.rs` placeholder rows + timed-out Retry; `embeds.rs` `footer_h` + upstream's `options` list + both test sets; `interactions.rs` `select_picks.remove` + `store.lurking_in` guard; `voice_menu.rs` upstream's `radio_row_sub`, its fork-only `device_subtitle`/`default_subtitle` dropped because `VoiceUi::device_subtitle` now does the same job — see the entry below). Updater left disabled (`updater.rs` `start` returns `None`, settings row shows the disabled note).
- Checkout layout (2026-12-10): the `sunveloper` worktree was removed and `C:/1/_Rust/RustCord` is now checked out on `sunveloper` (all fork-only code lives there; `main` has none of it, e.g. no `wide_cards`). Work and commit there, then `git push origin sunveloper`. Check `git branch --show-current` first.
- Build: PATH needs `/c/Program Files/CMake/bin` first (also for `cargo test`/`cargo check`: mingw cmake breaks `libopus_sys`); `cmd //c build-installer.cmd`; install with `python scripts/install.py --disable-discord --minimized-launch` (see "Install script and start minimized"). Remove `target/*/build/libopus_sys*` if CMake fails. Corrected 2026-12-10: the old note "`/S` hangs, use `--silent`" was wrong; `/S --no-launch` works. It hung because Git Bash rewrote `/S` into a path (set `MSYS_NO_PATHCONV=1`) and a same-version reinstall then waited on the 'Reinstall' dialog.
- Test commands: `cargo test -p rustcord` has **no `--lib` target** (the app is a bin crate) — filter by module or test name instead, e.g. `cargo test -p rustcord ui::embeds` or `cargo test -p rustcord start_minimized`.
- Build times on this PC (6-core, warm `target`): first build with BoringSSL ~7m50s + ~40 s for `rustcord-setup`; a rebuild after a source change in `apps/rustcord` ~3.5 min. The installer is unsigned (`No update key on this PC: not signed`) unless an update key is present; installed copies only update to signed installers.
- LLVM (from 0.4.48, upstream #320/#371): BoringSSL's `btls-sys` bindings need libclang, so `build-installer.cmd` stops with `LLVM is missing: install it, see the README's Quick Start.` when `%ProgramFiles%\LLVM\bin\libclang.dll` is absent (README step 1 now lists `winget install -e --id LLVM.LLVM`).
- bindgen gotcha on this PC: with `C:\mingw64\bin` on `PATH` (MSYS2 gcc/clang/libclang/nasm live there), `btls-sys` parses the mingw headers and fails: `error: btls-sys@0.5.6: could not generate bindings: clang diagnosed error: C:/mingw64/x86_64-w64-mingw32/include\stdlib.h:388:47: error: expected ';' after top level declarator` (also `time.h`). Verified fixes, either one: build with `C:\mingw64\bin` off `PATH` (copy `nasm.exe` somewhere on the shorter PATH first), or keep it and `export BINDGEN_EXTRA_CLANG_ARGS="-target x86_64-pc-windows-msvc"`. LLVM 23.1.7 is what is installed now; before that, `export LIBCLANG_PATH="C:\mingw64\bin"` (MSYS2 clang 19.1.1 there) also built fine and is no longer needed. Installers from the two libclangs differ in size (23.3 MB vs 25.4 MB); both run.
- First full build after adding BoringSSL takes ~8 min (warm `target`, plus ~40 s for `rustcord-setup`). `LNK4098/LNK4217 floor/malloc` warnings from `libopus_sys` are pre-existing noise, link succeeds.
- Debug builds: use a throwaway worktree, never commit its logging.

## Installer build gotchas (2026-12-07)

Found while building the Windows installer from the composer-scroll-height-fix worktree. Do not rewrite the Workflow build bullet above.

- PATH order: `/c/mingw64/bin/cmake` (CMake 3.30.4) comes before `/c/Program Files/CMake/bin/cmake` (CMake 4.4.2). 3.30.4 has no `Visual Studio 18 2026` generator, so `libopus_sys`'s cmake build fails with `CMake Error: Could not create named generator Visual Studio 18 2026` on this PC (VS 18 BuildTools at `C:/Program Files (x86)/Microsoft Visual Studio/18/BuildTools`, MSVC 14.51). Fix: put `/c/Program Files/CMake/bin` first in PATH. `cmd.exe` started from bash does NOT inherit the bash PATH change, so `build-installer.cmd` still saw 3.30.4 until PATH was set inside the cmd command.
- `CARGO_TARGET_DIR` does not move the installer payload. `apps/setup/build.rs` looks for `../../target/release/rustcord.exe.gz` relative to `CARGO_MANIFEST_DIR` (the worktree), and sets cfg `has_payload` only when both `.gz` files are newer than their `.exe`. A shared `CARGO_TARGET_DIR` in another worktree produces a 578 KB `rustcord-setup.exe` with no payload (a real one is ~19 MB). To reuse another worktree's target, make a directory junction (`mklink /J`) named `target` in the building worktree. A Git-bash symlink is not enough for the relative path the build script uses.
- `cargo clean -p rustcord-setup` deletes the whole package's artifacts, including `rustcord-pack.exe` and `rustcord-uninstall.exe`, so the next pack step fails. Rebuild `--bin rustcord-uninstall --bin rustcord-pack` and rerun `rustcord-pack.exe` before building `--bin rustcord-setup`. Never clean between pack and the setup build.
- `build-installer.cmd` calls `target\release\rustcord-pack.exe` with a relative path, so it only works when the target dir is the worktree's own `target`.

## Thread right-click menu

- Fork-only addition; upstream has no thread menu.
- Items: Mute Thread / Unmute Thread, Notification Settings (default label "Use Channel Default"), Delete Thread (danger; only with MANAGE_THREADS or thread owner), Copy Thread ID. Nothing else.
- `ui/sidebar.rs`: `ChannelRow::Thread` arm sets `channel_menu` on `secondary_clicked()`. `ui/channel_menu.rs`: `thread_menu_rows`, `thread_can_delete` (unit test). Delete reuses `ChannelAct::Delete` (`ui/server.rs` `ServerDialog::DeleteChannel` shows title/button "Delete Thread" and the plain thread name, no `#`, when the target is a thread).
- Works without joined state (`member` null).
- NOT manually verified in the app.

## Device names in the voice menu

- Was a fork-only tweak; upstream now does it itself: `VoiceUi::device_subtitle` (`voice_call.rs`, test `the_default_device_row_names_the_device_like_discord`) names the default device ("Windows Default (<device>)" on Windows, the plain "macOS Default" / "System Default" elsewhere) and a pinned one by its name. The fork's `ui/voice_menu.rs` `device_subtitle`, `default_subtitle` and `default_subtitle_tests` became dead code in the 2026-12-13 merge and were deleted — do not re-add them.
- Input/output submenu radio list: the unpinned row (`c.id.is_none()`, "System Default") draws with upstream's `radio_row_sub(ui, &t, default_label, default_sub, sel)` — `voice_call::system_default_name()` plus the device's name —; every other row uses `c.label`. `radio_row` clips the text at the radio and shows the full label on hover. (Before the 2026-12-13 merge every row used `c.label`.)
- Settings -> Voice already showed names (`VoiceUi::device_label`), unchanged.
- NOT verified in the app.

## Spellcheck default off

- Fork-only; upstream default is `true`, so a merge from main may conflict on that line.
- `features.rs` `LocalPrefs::default`: `spellcheck: false`. `spellcheck.rs` `ENABLED` initial value `false` (no red underlines before prefs load). The 2026-12-13 merge kept it off (upstream's line there is `spellcheck: true`) and adopted upstream's `time_format: None` from the same hunk.
- `LocalPrefs` is `#[serde(default)]`: a missing key follows the new default (fresh profiles); a saved `spellcheck=true` stays true.
- Toggle: Settings -> Appearance -> Chat Box -> Spellcheck (`ui/settings.rs` `appearance_tab`), or right-click the message box -> Spellcheck. The earlier note "Text & Images" was wrong (corrected). Owner confirmed turning it off removes the red underline; a saved `spellcheck=true` in prefs.json beats the new default, so an existing profile must switch it off once.

## Draft persistence

- Fork-only. Unsent message-box text and attached-but-unsent files (incl. pasted images) survive restart, per account. NOT verified in the app.
- Code: `apps/rustcord/src/drafts.rs` (`DraftSync`, `RustCord::tick_drafts/save_drafts/restore_drafts`, pure fns `parse`, `to_json`, `sanitize`, `prune_missing`, `merge_text`, `orphans`; tests `cargo test -p rustcord drafts`).
- Files (account config folder, beside `nav.json`): `drafts.json` = `{ "<channel_id>": { "text": "...", "files": [ { "name", "path", "size", "is_image" } ] } }`; folder `draft_files/` = copies of in-memory uploads (`<channel>-<ms>-<n>-<sanitized name>`).
- Save: `tick_drafts` (called each frame next to the `nav_dirty` flush in `app.rs` update) snapshots `drafts` + `uploads` uris; on change, writes 1.5 s later; also in `on_exit` and `leave_account`. Skips write if JSON equals last written. Empty entries dropped; no entries = `drafts.json` deleted. Same skip rules as `save_nav` (demo, non-Main screen, RUSTCORD_KEEP_OTHERS test window).
- Disk uploads store the user's path (never deleted by us). Memory uploads are copied once to `draft_files/`; the copy is deleted when the upload is sent or removed (detected on the next save), 60 s later so a send still reading it is safe. A corrupt `drafts.json` is renamed `drafts.json.bad`, logged at ERROR, and `draft_files/` is NOT swept.
- Restore: once `account` is known (`restored_for` != account), text goes only into empty slots (`merge_text`), files only into channels with no uploads. Missing files are pruned (logged). Images <= 8 MiB are read back into memory for the preview; others stay `Disk`. Orphans in `draft_files/` not named by `drafts.json` (and not live copies) are deleted at restore.
- Deleted channel (`remove_channel_and_navigate`) drops out via the normal snapshot diff. Account switch: `leave_account` saves, clears `uploads`, unloads.
- Privacy: plain text on disk in the account folder. Logs (`op=drafts_*`) carry counts/ids only.
- Known limits: a >8 MiB pasted image restores as `Disk` of our copy; it is swept at the next start after sending. Reply/edit state not kept. Legacy single-login adoption also copies `drafts.json` (`accounts.rs`).
- Upstream merge risk: `app.rs` (`draft_sync` field, `tick_drafts`, `save_drafts` calls in `on_exit`/`leave_account`), `main.rs` (`mod drafts`), `accounts.rs` file list.

## Full-width cards

- Fork-only. Settings -> Appearance -> Messages -> "Full-width cards"; prefs key `wide_cards` (`LocalPrefs`, default true; old prefs.json without the key follows the default). Off = upstream caps. Short non-wrapping classic embeds were half width until `card_min_width` (2026-12-10, owner screenshot); installed in `af407b3`, owner confirmation of the look still pending.
- Helper `card_cap(wide, cap)` in `ui/embeds.rs` (tests: `cargo test -p rustcord card_cap`; prefs: `cargo test -p rustcord wide_cards`).
- Follow the switch: classic embed `max_w` default (GRID_W+5) and rich-gallery 520; Components V2 container (600), section (560), media gallery (520; grid height capped 420 in wide mode), separator line (560), select menu (400, fills container).
- Classic embed text column min width = `card_min_width(wide, floor, col_w, wrapped)`: wide on => always `col_w` (card fills `min(available_width, max_w)`, never shrinks to short text); wide off => shrink-to-content (`floor`) unless text wrapped. Tests: `cargo test -p rustcord card_min_width`. Other card kinds (V2 container/section, music card) already use `available_width().min(card_cap)`: unchanged.
- Not changed: embed card widened to big media (media width + 32), single image `fit` limits (images never upscale), `max_media` 400x300, attachments in chat.rs (550), action-row `allocate_ui_with_layout`.
- Upstream merge risk: `embeds.rs` width lines (`card_cap` call sites), `features.rs` `LocalPrefs`, `settings.rs` Messages section.

## Multi-select menus

- Fork-only. A string select (`kind 3`) with `max_values > 1` is multi: option clicks toggle picks (list stays open), a `Done` footer submits all at once. Single-select (max_values 1/absent) unchanged: one click sends one value. NOT verified in the app.
- State: `RustCord.select_picks: HashMap<(msg, custom_id), Vec<String>>` (`app.rs`, cleared on session reset and in `start_interaction` after submit). Until the first toggle the picks come from options with `default == true`.
- Actions: `UiAction::PickOption { msg, custom_id, value, max, base }` handled in `ui/chat.rs`; helpers `toggle_pick`, `can_submit`, `picks_in_option_order`, `multi_label` in `ui/embeds.rs` (tests: `cargo test -p rustcord select_picks`). Done is enabled when picks >= `min_values` (default 1). Log: `op=select_submit msg= custom_id= count=` (no values).
- Closed box label: comma-joined labels, `N selected` for more than 2.
- Known nits (reviewer): `max_values` not clamped to Discord's 25; a `min_values` above `max_values` is unsatisfiable; picks for deleted messages stay until session reset; stale values (an option removed by an edit) still count in the length.
- Upstream merge risk: `embeds.rs select_menu`, `chat.rs UiAction`, `app.rs` field, `interactions.rs start_interaction`.

## Member list spinner
- Symptom: right sidebar spins forever after 'Show Member List'. Root cause confirmed and fixed for threads/forum posts (see Root cause/Fix below); mitigation kept for other cases.
- Mechanism: `members.rs member_list_ui` draws stand-in rows (upstream's `chat_placeholder::user_rows` since the 2026-12-13 merge; a spinner before) while `store.member_lists[(guild, list_id)]` is absent. Key is filled only by GUILD_MEMBER_LIST_UPDATE (`store.rs member_list_update`, keyed by Discord's `id`), after op 37 (`backend.rs member_subscription`). If our computed `list_id_for` differs from Discord's id, the list is stored under another key and the spinner never ends.
- Mitigation (`members.rs`): timer per channel in egui temp data (`member_list_wait`). >4 s: one automatic `subscribe_members`; >8 s: text 'No member list for this channel' + Retry link (re-sends subscribe, restarts timer). Timer resets when the panel was hidden >1.5 s. The wait itself draws upstream's `chat_placeholder::user_rows` stand-in rows (no spinner since the 2026-12-13 merge); the >8 s text and Retry draw under them.
- Root cause (confirmed from logs): for threads/forum posts op 37 was sent with the thread id and Discord never replied with GUILD_MEMBER_LIST_UPDATE.
- Fix: `Store::member_list_channel` maps a thread to its parent; used by `list_id_for` (parent permission_overwrites) and `subscribe_members` (parent channel id).
- Diagnose from logs (never logs names), grep `op=member_list`:
  - `state=waiting guild= channel= list_id= known_lists=` computed id vs ids already stored for the guild; a received id absent from our computed one = id mismatch.
  - `state=subscribe ... sent=` / `subscribe_dropped reason=no_gateway` (backend.rs) = op 37 sent or dropped.
  - `state=update guild= list_id= kind=SYNC,..` (store.rs) = Discord's list ids received. No `update` after `subscribe sent=true` = Discord sent nothing (channel without list, or subscription rejected).
  - `state=resubscribe` / `retry_clicked` = fail-soft paths hit.
- Verified by owner in the installed build (`2ff25a8`): thread member list shows names.

## Long messages

Composer viewport height is capped at 40% of window height, clamped to 56–300 points, and scrolls inside (`ScrollArea::vertical` around the composer `TextEdit`, ui/chat.rs). Text over Discord's limit (`over_limit`) is no longer refused: it becomes a `message.txt` upload on that channel and is sent with empty content (other pending uploads go too). Name picked by `drafts::next_message_name` (message.txt, message_2.txt, ...; unit test `message_name_picking`). The upload is an in-memory `PendingUpload`, so the existing draft_files copy mechanism keeps it across restarts and deletes it after send/remove. Scheduled sends still show the too-long modal. If the upload is refused (no ATTACH_FILES, 10 files) the text stays in the box.

Gotcha: egui 0.29.1 clamps a `ScrollArea` to its available rect and inherits the parent layout for its content. Calling `set_max_height` on the centered horizontal row moves its cursor and makes even an empty composer take the full cap. `composer_scroll` instead starts a bounded top-down child at the row's available origin and allocates only its measured size back into the row. Keep auto-shrink and override egui's 64-point minimum so a 56-point cap holds. Text and overlays clip to the viewport; the horizontal row keeps its 56-point buttons. Regression: `cargo test -p rustcord --bin rustcord composer_scroll_height`.

Log: `op=long_message_to_file len= limit= filename= channel=` (never the text).

The composer's TextEdit also carries upstream's right-to-left selection: `rtl_selection` (`ui.painter().add(Shape::Noop)`) is added before `composer_scroll` so `paint_rtl_selection` fills a shape behind the text.

Files: ui/chat.rs (composer + send branch), drafts.rs (name fn). Upstream merge risk: the composer TextEdit is now wrapped in a ScrollArea closure; upstream edits to that block will conflict.

## Updater disabled (fork) and the tray's Check For Updates

- The fork keeps RustCord's self-updater off: `updater.rs Updater::start` returns `None`, and `ui/settings.rs` About shows "Updates are disabled in this build, so it doesn't update itself. New versions are on GitHub." with the row disabled. A merge that re-enables the upstream Check Now / Open Releases flow in that row undoes a fork decision.
- The 2026-12-13 merge added upstream's tray item "Check For Updates..." (`tray.rs` `TrayAction::CheckForUpdates` → `app.rs`: `show_window`, Settings → About, `check_now()` only when `self.updater` is `Some`). With the updater off it opens the About tab and does nothing. **Open**: either hide that tray item when the updater is `None`, or point it at `updater::LATEST_PAGE` (what upstream does with its "Open Releases" button).
- Installers built on this PC are unsigned (`No update key on this PC: not signed`), and an installed copy only updates to a signed installer.

## Install script and start minimized
- `--minimized` (main.rs `start_minimized(args)`, handled in `RustCord::update` only once the gate `should_start_minimized_now` opens — `start_min_frames >= 3` after `hwnd` is known; `start_minimized` is also true for upstream's `autostart::started_minimized()` = `--start-minimized` in the Windows sign-in entry): hides to tray via `hide_to_tray` when `prefs.minimize_to_tray && tray_available()`, else `ViewportCommand::Minimized(true)`. Logs `op=start_minimized tray=<bool>`. `restart()` forwards args, so the flag survives a restart. `RustCord::show_window` is `pub(crate)` (overlay.rs calls it).
  - Bug: after `--minimized`, tray Open showed only a taskbar button, no window. Suspected root cause (eframe half confirmed in code: `eframe-0.29.1/src/native/epi_integration.rs:310` calls `set_visible(true)` after the first paint; the rest NOT confirmed at runtime): `update` ran `to_tray` on the first frame with hwnd known, but eframe creates the window invisible and shows it after that first paint; the later show/placement fought `to_tray`'s SW_HIDE + minimized placement, leaving window state out of sync with `window_hidden=true`, so `from_tray` SW_RESTORE gave a taskbar button only.
  - Fix (checked 2026-12-10 on the installed `af407b3` build: log `op=start_minimized tray=true frames=3`; a posted tray click took the main window from iconic at -32000,-32000 to 1936x1048 at -8,-8 and logged `op=show_window ... visible_before=true hidden_flag=true`; no screenshot, real tray click or real logon tested): `should_start_minimized_now(pending, hwnd, frames, windows)` waits `start_min_frames >= 3` after hwnd is known, so `to_tray` runs on a window eframe already shown (same as close-to-tray). Logs `op=start_minimized tray=<bool> frames=<n>` and, in `show_window`, `op=show_window hwnd= visible_before= hidden_flag=`. Check these lines first if it recurs. Lesson: never change window show state in the first frames of an eframe app.
  - Regression 2026-12-13, installed 0.4.48 (upstream merge `3b16de7`): `--minimized`, then the tray's Open showed no window. Log had only `window: started minimized, in the notification area` (upstream's path) and never `op=start_minimized`; the click logged `op=show_window hwnd=22545094 visible_before=true hidden_flag=true` and left the window at rect (-32000,-32000)-(-31840,-31972), 160x28, `IsIconic=false`, DWM cloak 0. A SetWindowPos from outside brought it back at a sane rect (window and content fine): only the park/restore was wrong. `window.json` held `{"x":26,"y":26,"width":1280,"height":800,"maximized":true}`. Verified fixed on the same day (see the Fix bullet's status).
  - Cause: the merge left two start-minimized paths in `RustCord::update`. Upstream's ran on the frame after the first (`mem::take(&mut self.start_minimized)`, then `tray::start_minimized`, then `park`, plus `tray::cloak(hwnd, true)` on the first frame), so it parked before eframe had ever shown the window normally and `from_tray`'s SW_RESTORE had no normal rect (`park`'s `WPF_SETMINPOSITION` at -32000 stayed). The fork's gated path (`should_start_minimized_now`, `start_min_frames >= 3`) never ran: the flag was already taken.
  - Fix (2026-12-13): removed upstream's branch and its first-frame `crate::tray::cloak(self.hwnd, true)` from `RustCord::update` (`apps/rustcord/src/app.rs`), and the then-unused `tray::cloak` / `tray::start_minimized` from `apps/rustcord/src/tray.rs` with their non-Windows stubs and re-exports. The gated path is now the only consumer of the flag; `op=start_minimized tray=<bool> frames=<n>` logs it again. Lesson: one start-minimized path only, and park a window only after it has been shown. A merge that brings upstream's `mem::take(&mut self.start_minimized)` branch back re-breaks the tray's Open. Verified 2026-12-13 on the installed build carrying the fix (rebuilt installer, `install.py --disable-discord --minimized-launch`): startup logs `op=start_minimized tray=true frames=3`; a posted tray left click (method below) logged `op=show_window` and took the main window from rect (-32000,-32000) 160x28, `IsIconic=true`, to 26,26-1306,826 (1280x800), `IsIconic=false`, `IsWindowVisible=true`. Not checked by a real mouse click or a screenshot, and the fix was still **uncommitted** in the tree at that point.
  - Log file: `%APPDATA%\RustCord\RustCord\config\rustcord.log` (fresh each run; previous run in `rustcord-previous.log`), not under `%LOCALAPPDATA%`.
  - Tray test without clicking: EnumWindows + GetWindowThreadProcessId for the rustcord pid; `PostMessage(<class RustCordTrayWindow>, 0x8001, 0, 0x0202)` = left click (`WM_APP+1`, `WM_LBUTTONUP`). The main window's class is `Window Class`.
  - Owner PC state 2026-12-10 (from `install.py --disable-discord`): `Run\RustCord` enabled; Discord `Run` and `Startup\Discord.lnk` disabled in StartupApproved. Discord may re-enable them on update: rerun the script.
- `python scripts/install.py [--setup PATH] [--exe PATH] [--interactive] [--timeout SEC=120] [--no-startup] [--no-launch] [--minimized-launch] [--disable-discord] [--remove]` (stdlib, Windows only, HKCU). Default exe `%LOCALAPPDATA%\Programs\RustCord\rustcord.exe`.
  - Default flow: (1) setup = `--setup` else newest (version-aware) `dist/RustCordSetup-*.exe` under repo root, none => exit 1. (2) `taskkill /F /IM rustcord.exe` and `RustCordSetup*.exe` (exit 128 ignored), poll up to 10 s until gone. (3) run setup with `/S --no-launch` (silent default; `--interactive` drops `/S`); timeout kills it, exit 1; non-zero setup exit => exit 1. (4) register startup (below; `--no-startup` skips). (5) Popen exe detached (DETACHED_PROCESS|CREATE_NEW_PROCESS_GROUP), no args; `--no-launch` skips, `--minimized-launch` adds `--minimized`.
  - Gotcha: Git Bash MSYS path conversion rewrites `/S` when typing the setup exe by hand; set `MSYS_NO_PATHCONV=1`. Python subprocess is unaffected.
  - Gotcha: same-version reinstall shows a 'Reinstall' dialog and hangs without `/S`; hence silent default + timeout.
  - Writes `Run\RustCord` = `"<exe>" --minimized`; ALWAYS rewrites `Explorer\StartupApproved\Run\RustCord` (REG_BINARY, 12 bytes): first byte `02` enabled, `03` disabled.
  - `--disable-discord`: sets `StartupApproved\Run\Discord` and `StartupApproved\StartupFolder\Discord.lnk` to `03`, deletes nothing. Discord stock uses `Run\Discord` + `Startup\Discord.lnk`.
  - `--remove`: deletes the RustCord Run value and its StartupApproved value only; no kill/install/launch.
  - Prints one line per action. Exit 0 ok; 1 on error or non-Windows (one-line reason on stderr).
  - Gotcha: Windows or an app uninstall may flip StartupApproved to `03`; hence rewritten every run.
  - Tests: `python scripts/test_install.py` (pure functions; no registry, kill or install).
