# Fork notes (sunveloper branch)

Local notes for the `sunveloper` branch. Not upstream.

## Components V2 action row shifts left after scroll (UNTESTED FIX)

- Symptom: Components V2 bot message (container kind 17 with text kind 10 + action row kind 1 holding a select menu kind 3), Default chat mode. After scrolling up past it, the body draws left over the sidebar (clip starts x=375, body at x=144).
- Evidence (debug log, msg 1579155852298952805): container text at x=467..1031 is normal; the kind 1 action row ui reports `max_rect` x=144..1031, y from the container top; the select box and following text inherit x=144. Rows above (`message_row`, `row_vertical`) are normal (x=375/447).
- Suspected cause (unconfirmed): `ui.horizontal_wrapped` in `ui/embeds.rs` `component_ui` kind 1 (egui 0.29.1 main_wrap layout) lets the child ui wrap back to the left of a wider rect when its content (select box 400 px) exceeds the column.
- Attempted fix: now in `apps/rustcord/src/ui/embeds.rs` kind 1 on this branch (installed build), still NOT verified against a real repro (repro thread deleted); the dbg-layout worktree was removed. Kind 1 wrapped in `allocate_ui_with_layout(vec2(w, 0.0), Layout::top_down(Align::Min), ..)` with `set_max_width(w)`.
- Status: NOT verified. The affected thread was deleted by the owner, so the repro is gone. Not committed to `sunveloper`. Verify by scrolling past a V2 message with a select menu inside a container, then check `dbg_component_ui_k1` left == container left.

## Thread order in sidebar

- `store.rs` `channel_rows`: joined threads sorted by id (creation) newest first, matches Discord.
- A debug build made from `aa6b4ab` (before commit `49e4bd8`) has the old last-activity order. Do not judge ordering from `dbg-layout` builds.

## Thread right-click menu

- Fork-only addition; upstream has no thread menu.
- Items: Mute Thread / Unmute Thread, Notification Settings (default label "Use Channel Default"), Delete Thread (danger; only with MANAGE_THREADS or thread owner), Copy Thread ID. Nothing else.
- `ui/sidebar.rs`: `ChannelRow::Thread` arm sets `channel_menu` on `secondary_clicked()`. `ui/channel_menu.rs`: `thread_menu_rows`, `thread_can_delete` (unit test). Delete reuses `ChannelAct::Delete` (`ui/server.rs` `ServerDialog::DeleteChannel` shows title/button "Delete Thread" and the plain thread name, no `#`, when the target is a thread).
- Works without joined state (`member` null).
- NOT manually verified in the app.
