# Composer scroll height

## Goals
- Fix the composer on `sunveloper` at `3cfbe99`. Empty and one-line drafts keep the normal row height; wrapped lines and explicit newlines grow the row only as needed. Drafts taller than the existing viewport cap scroll within the composer. Deleting text shrinks the row again.
- Keep the existing cap `clamp(0.4 * screen_height, 56, 300)` in egui points. A tiny viewport must not silently use ScrollArea's default 64-point minimum instead of the 56-point cap.

## Non-goals
- No change to Discord character counting, Nitro limits, scheduled sends, or the `message.txt` upload fallback.
- No release build, installer, push, or merge to upstream `main` in this task.

## Design
- `apps/rustcord/src/ui/chat.rs`: `3cfbe99` sets the cap on the entire centered horizontal row. egui 0.29.1 `Placer::set_max_height` updates the row cursor bounds, so the right-side buttons can be centered in the enlarged region even when the editor shrinks. The `ScrollArea` content UI also inherits its parent's layout unless overridden; centered horizontal content can reserve space around a short editor.
- Keep the horizontal row and existing controls. Give only the scroll area a bounded, top-down child UI starting at the row's available origin. Let the child allocate its measured height back into the row. Do not widen the height of the shared row cursor. Keep vertical auto-shrink and keep the scroll viewport's minimum at or below its cap.
- Keep wrapping, input focus, and existing paint paths. Check that the scroll viewport still clips the editor and its overlays when the draft overflows.

## Implementation plan
1. Base the fix on `3cfbe99` in an isolated worktree, not the current upstream-based integration snapshot. Do not alter the existing `sunveloper` checkout during implementation.
2. In `apps/rustcord/src/ui/chat.rs`, add a headless egui regression test against the actual composer scroll layout in a row with the existing 56-point side controls. Check empty/one-line height, growth for wrapping and newlines, capped overflow, and return to baseline after shrink. Run against the old layout first and record the height mismatch.
3. Apply the minimal layout fix in the same file. Update the existing Long messages gotcha in `docs/fork-notes.md`. Use `TODO.md` to track implementation and remove it when completed.
4. Rerun the targeted test and inspect the diff against the baseline. Review that the send path is unchanged, then hand over the isolated fix without merging into upstream `main`.

## Verification
- `cargo test -p rustcord --bin rustcord composer_scroll_height` (targeted test only).
- `cargo check -p rustcord --bin rustcord` (typecheck only, if available without a blocked full build).
- `git diff --check 3cfbe99` and review `git diff 3cfbe99 -- apps/rustcord/src/ui/chat.rs docs/fork-notes.md`.
