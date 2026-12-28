//! Merge-regression checks for the fork invariants a `sunveloper` merge from
//! upstream must keep (see docs/fork-notes.md).
//!
//! `apps/rustcord` is a bin-only crate (no lib target, no `rustcord::`
//! module to import), so these tests read the merged sources with
//! `include_str!` and fail when a merge drops or reorders a fork rule.

const FEATURES: &str = include_str!("../src/features.rs");
const DRAFTS: &str = include_str!("../src/drafts.rs");
const UPDATER: &str = include_str!("../src/updater.rs");
const TRAY: &str = include_str!("../src/tray.rs");
const APP: &str = include_str!("../src/app.rs");
const CHAT: &str = include_str!("../src/ui/chat.rs");
const EGUI_WINIT: &str = include_str!("../../../crates/vendor/egui-winit/src/lib.rs");
const FORK_NOTES: &str = include_str!("../../../docs/fork-notes.md");

/// The checkout has CRLF working copies; compare against LF text.
fn lf(src: &str) -> String {
    src.replace("\r\n", "\n")
}

fn block<'a>(src: &'a str, start: &str, end: &str) -> &'a str {
    let i = src.find(start).unwrap_or_else(|| panic!("missing {start:?}"));
    let rest = &src[i..];
    let j = rest.find(end).unwrap_or_else(|| panic!("missing {end:?} after {start:?}"));
    &rest[..j]
}

#[test]
fn local_prefs_defaults_keep_fork_spellcheck_off_and_wide_cards_on() {
    let src = lf(FEATURES);
    let defaults = block(&src, "impl Default for LocalPrefs {", "\n/// The Nitro client theme");
    assert!(defaults.contains("spellcheck: false,"), "fork default spellcheck false");
    assert!(defaults.contains("wide_cards: true,"), "fork default wide_cards true");
    assert!(defaults.contains("ctrl_enter_send: false,"), "upstream default ctrl_enter_send false");
    assert!(!defaults.contains("spellcheck: true"), "upstream's spellcheck: true must not win");
}

#[test]
fn drafts_restore_builds_pending_upload_with_anonymise_none() {
    let src = lf(DRAFTS);
    let push = block(&src, "list.push(PendingUpload {", "});");
    assert!(push.contains("anonymise: None"), "restored upload follows AnonymiseFileNames' default");
    assert!(push.contains("description: String::new()"), "upstream description field present");
    assert!(push.contains("spoiler: f.name.starts_with(\"SPOILER_\")"), "spoiler from filename prefix");
}

#[test]
fn updater_start_stays_disabled_for_the_fork() {
    let src = lf(UPDATER);
    let start = block(&src, "pub fn start(", "let pretend");
    assert!(start.contains("return None;"), "fork disables the self-updater");
    assert!(!start.contains("Install::find"), "no install probe before the fork's early return");
    assert!(!start.contains("FIRST_CHECK"), "no updater thread before the fork's early return");
}

#[test]
fn tray_reexports_keep_upstream_items_without_removed_fork_start_minimized() {
    let src = lf(TRAY);
    let reexport = block(&src, "pub use win::{", "};");
    for want in ["ask_other_to_show", "clear_notifications", "set_quitting"] {
        assert!(reexport.contains(want), "windows re-export keeps {want}");
    }
    assert!(!reexport.contains("cloak"), "cloak stays removed");
    assert!(!reexport.contains("start_minimized"), "start_minimized stays removed");
    assert!(!src.contains("fn cloak("), "no cloak fn reappears in tray.rs");
    assert!(!src.contains("fn start_minimized("), "no start_minimized fn reappears in tray.rs");
}

#[test]
fn app_has_one_gated_start_minimized_path() {
    let src = lf(APP);
    assert!(!src.contains("fn first_pass("), "dead first_pass fn stays removed");
    assert!(!src.contains("crate::tray::start_minimized"), "upstream's start_minimized path stays removed");
    assert!(!src.contains("crate::tray::cloak"), "upstream's first-frame cloak stays removed");
    assert!(!src.contains("mem::take(&mut self.start_minimized)"), "one start-minimized path only");
    assert!(
        src.contains("should_start_minimized_now(self.start_minimized, self.hwnd, self.start_min_frames, cfg!(windows))"),
        "only the gated path consumes the flag"
    );
    assert!(src.contains("start_minimized: crate::start_minimized("), "--minimized wired");
    assert!(src.contains("|| crate::autostart::started_minimized()"), "autostart's start-minimized wired");
}

#[test]
fn chat_send_branch_orders_scheduled_over_limit_then_translation_then_message_file() {
    let src = lf(CHAT);
    let send = block(&src, "let over = over_limit(&text,", "} else if (!text.is_empty() || has_uploads)");
    let at = |needle: &str| {
        send.find(needle).unwrap_or_else(|| panic!("send branch missing {needle:?}"))
    };
    let alert = at("self.compose.too_long = Some((len, limit, None));");
    let translate = at("self.hold_for_translation(ch, &text)");
    let message_file = at("next_message_name(&taken)");
    let scheduled = at("self.send_scheduled(ch, text);");
    assert!(alert < translate, "scheduled over-limit alert goes before Auto Translate");
    assert!(translate < message_file, "Auto Translate goes before message.txt");
    assert!(message_file < scheduled, "message.txt goes before scheduled send");
}

#[test]
fn egui_winit_accesskit_focus_fallback_is_wired() {
    let src = lf(EGUI_WINIT);
    let call = block(&src, "accesskit.update_if_active(|| {", "});");
    assert!(call.contains("focus_a_node_in_the_tree(&mut update);"), "sanitizer runs before update_if_active");
    let fallback = block(&src, "fn focus_a_node_in_the_tree(", "\n}\n");
    assert!(fallback.contains("update.focus = tree.root;"), "missing focus falls back to the root");
}

#[test]
fn egui_winit_focus_fallback_logs_at_debug() {
    let src = lf(EGUI_WINIT);
    let fallback = block(&src, "fn focus_a_node_in_the_tree(", "\n}\n");
    let guard = fallback
        .find("if !update.nodes.iter().any(|(id, _)| *id == update.focus) {")
        .expect("fallback runs only when the focus is absent from nodes");
    let log = fallback.find("log::debug!").expect("fork logged the fallback at debug (fork-notes.md line 160)");
    let assign = fallback.find("update.focus = tree.root;").expect("falls back to the root");
    assert_eq!(fallback.matches("log::debug!").count(), 1, "one debug log for the fallback");
    assert!(guard < log && log < assign, "debug log sits inside the missing-focus guard, before the fallback");
    let entry = &fallback[log..assign];
    assert!(
        entry.contains("\"op=accesskit_focus_fallback missing_focus={} root={} nodes={}\""),
        "debug log names the op and the three context placeholders"
    );
    assert!(
        entry.contains("update.focus.0") && entry.contains("tree.root.0") && entry.contains("update.nodes.len()"),
        "missing_focus, root and nodes values passed to the debug log"
    );
}

#[test]
fn fork_notes_accesskit_fix_names_live_symbol_and_test() {
    let notes = lf(FORK_NOTES);
    let lib = lf(EGUI_WINIT);
    let marker = "`cargo test -p egui-winit ";
    let line = notes.lines().find(|l| l.contains(marker)).expect("fork-notes line with the egui-winit test command");
    let filter = line.split(marker).nth(1).and_then(|r| r.split('`').next()).unwrap_or("");
    assert!(
        !filter.is_empty() && lib.contains(filter),
        "documented egui-winit filter {filter:?} matches no symbol in lib.rs (runs 0 tests)"
    );
    assert!(!notes.contains("sanitize_accesskit_focus"), "fork-notes names a function that no longer exists");
    assert!(notes.contains("focus_a_node_in_the_tree"), "fork-notes names the current AccessKit fallback fn");
}
