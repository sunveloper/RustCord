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
const EMBEDS: &str = include_str!("../src/ui/embeds.rs");
const SIDEBAR: &str = include_str!("../src/ui/sidebar.rs");
const INTERACTIONS: &str = include_str!("../src/ui/interactions.rs");
const FORK_NOTES: &str = include_str!("../../../docs/fork-notes.md");
const FORK_MERGES: &str = include_str!("../../../docs/fork-merges.md");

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

#[test]
fn conflicted_sources_have_no_conflict_markers() {
    for (name, src) in [
        ("app.rs", APP),
        ("tray.rs", TRAY),
        ("ui/chat.rs", CHAT),
        ("ui/embeds.rs", EMBEDS),
        ("ui/sidebar.rs", SIDEBAR),
        ("crates/vendor/egui-winit/src/lib.rs", EGUI_WINIT),
    ] {
        let src = lf(src);
        let bad: Vec<&str> = src
            .lines()
            .filter(|l| l.starts_with("<<<<<<<") || l.starts_with(">>>>>>>") || l.starts_with("|||||||"))
            .collect();
        assert!(bad.is_empty(), "{name} keeps conflict markers: {bad:?}");
    }
}

#[test]
fn multi_select_menu_is_keyed_by_draw_site_and_keeps_fork_state() {
    let src = lf(EMBEDS);
    let menu = block(&src, "fn select_menu(&self", "/// An open user, role, mentionable or channel menu");
    assert!(
        menu.contains("let menu = ui.id().with((\"select_menu\", m.id.0, &custom_id));"),
        "menu id is the draw site's (upstream 0.4.63 key)"
    );
    assert!(menu.contains("let open = !off && self.open_select == Some(menu);"), "open check uses the draw-site menu id");
    assert!(!menu.contains("open_select.as_ref().is_some_and(|(msg, id)|"), "old (msg, custom_id) open check stays out");
    assert!(menu.contains("let area = egui::Area::new(menu.with(\"list\"))"), "the list Area is keyed by the same menu id");
    assert_eq!(menu.matches("actions.push(UiAction::ToggleSelect(menu));").count(), 2, "box click and outside/Esc toggle the same menu id");
    assert!(
        menu.contains("let outside = area.response.clicked_elsewhere() && !resp.clicked() && !ui.rect_contains_pointer(rect);"),
        "a pick inside the list is not treated as an outside click"
    );
    assert!(
        menu.contains("actions.push(UiAction::PickOption { msg: m.id, custom_id: custom_id.clone(), value: o.value.clone(), max, base: picks.clone() });"),
        "multi rows toggle client-side picks"
    );
    assert!(
        menu.contains("actions.push(UiAction::Interact { channel: m.channel_id, msg: m.id, component_type: c.kind, custom_id: custom_id.clone(), values: Some(vec![o.value.clone()]) });"),
        "single-select rows still send immediately"
    );
    assert!(menu.contains("let footer_h = if multi { 44.0 } else { 0.0 };"), "multi menu reserves the Done footer");
    assert!(menu.contains(".max_height(list_h - 2.0 - footer_h)"), "the option scroll leaves room for the footer");
    assert!(menu.contains("let ok = can_submit(picks.len(), min);"), "Done disabled below min_values");
    assert!(menu.contains("values: Some(picks_in_option_order(&c.options, &picks))"), "submit sends picks in option order");
    assert!(menu.contains("self.select_picks.get(&(m.id, custom_id.clone()))"), "picks are read by message and custom_id");
}

#[test]
fn chat_keeps_fork_pick_option_wiring_with_upstream_toggle_select() {
    let src = lf(CHAT);
    assert!(
        src.contains("PickOption { msg: Id, custom_id: String, value: String, max: usize, base: Vec<String> },"),
        "fork PickOption action present"
    );
    assert!(src.contains("ToggleSelect(egui::Id),"), "upstream ToggleSelect takes the draw-site egui::Id");
    assert!(!src.contains("ToggleSelect { msg: Id, custom_id: String }"), "old tuple-keyed ToggleSelect stays out");
    let pick = block(&src, "UiAction::PickOption { msg, custom_id, value, max, base } => {", "UiAction::ToggleSelect(menu) =>");
    assert!(pick.contains("super::embeds::toggle_pick(&mut picks, &value, max);"), "pick toggles the pending list");
    assert!(pick.contains("self.select_picks.insert((msg, custom_id), picks);"), "pick stores per message+component");
    assert!(
        src.contains("UiAction::ToggleSelect(menu) => self.open_select = Some(menu).filter(|m| self.open_select != Some(*m)),"),
        "upstream one-line toggle kept"
    );
    let app = lf(APP);
    assert!(app.contains("pub open_select: Option<egui::Id>,"), "open_select stores the draw-site id");
    assert!(
        app.contains("pub select_picks: std::collections::HashMap<(Id, String), Vec<String>>,"),
        "fork select_picks map stays"
    );
    assert!(
        app.contains("self.open_select = None;\n        self.select_picks.clear();"),
        "session reset clears both the open menu and the pending picks"
    );
    let inter = lf(INTERACTIONS);
    let start = block(&inter, "pub(super) fn start_interaction(", "if self.interaction.is_some()");
    assert!(start.contains("self.open_select = None;"), "interaction closes the menu");
    assert!(start.contains("self.select_picks.remove(&(msg, custom_id.clone()));"), "interaction drops its pending picks");
}

#[test]
fn chat_scheduled_send_keeps_compressing_guard_and_has_uploads() {
    let src = lf(CHAT);
    let end = "} else if (!text.is_empty() || has_uploads) && self.slowmode_holds(ch)";
    let send = block(&src, "let over = over_limit(&text,", end);
    assert!(send.contains("self.compose.too_long = Some((len, limit, None));"), "scheduled over-limit alert stays fork-shaped (no file offer)");
    assert!(!send.contains("then_some(ch)"), "upstream's too-long file offer stays out of the fork send path");
    let over = send.find("self.compose.too_long = Some((len, limit, None));").unwrap();
    let translate = send.find("self.hold_for_translation(ch, &text)").unwrap();
    let message = send.find("next_message_name(&taken)").unwrap();
    let scheduled = send.find("} else if scheduled {").unwrap();
    assert!(over < translate && translate < message && message < scheduled, "fork order: scheduled alert, translation, message.txt, scheduled");
    assert!(send.contains("self.add_upload_bytes(ch, name.clone(), text.into_bytes());"), "over-limit text becomes message.txt");
    let sched = block(&src, "} else if scheduled {", end);
    let comp = sched.find("if self.compressing(ch) {").expect("scheduled send waits for compression");
    let wait = sched.find("Wait for compression to finish.").unwrap();
    let has_uploads = sched.find("} else if !text.is_empty() || has_uploads {").expect("scheduled branch keeps upstream has_uploads guard");
    let clear = sched.find("draft.clear();").unwrap();
    let call = sched.find("self.send_scheduled(ch, text);").unwrap();
    assert!(comp < wait && wait < has_uploads && has_uploads < clear && clear < call, "compressing guard, then has_uploads, then draft.clear and send_scheduled");
    assert!(src.contains(end), "slowmode branch uses upstream slowmode_holds");
    assert!(!src.contains("&& self.slowmode_left(ch).is_some()"), "old slowmode_left send guard stays out");
}

#[test]
fn tray_reexports_close_notification_and_toast_without_removed_fork_items() {
    let src = lf(TRAY);
    let list = block(&src, "pub use win::{", "};");
    let mut got: Vec<&str> = list
        .trim_start_matches("pub use win::{")
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    got.sort_unstable();
    let mut want = [
        "ask_other_to_show",
        "ask_others_to_quit",
        "clear_notifications",
        "close_notification",
        "flash_taskbar",
        "from_tray",
        "has_taskbar_button",
        "is_foreground",
        "notify",
        "others_running",
        "remove",
        "round_corners",
        "set_app_icon",
        "set_badge",
        "set_quitting",
        "set_tray_state",
        "taskbar_restarted",
        "start",
        "system_animations",
        "system_high_contrast",
        "system_light_theme",
        "take_keyboard_focus",
        "to_tray",
    ];
    want.sort_unstable();
    assert_eq!(got, want, "windows re-exports = upstream's list minus cloak/start_minimized/set_window_icons");
    assert!(src.contains("#[cfg(windows)]\nmod toast;"), "upstream's toast module is declared");
    assert!(src.contains("toast::clear();"), "tray remove uses upstream toast");
    let app = lf(APP);
    let action = block(&app, "TrayAction::CheckForUpdates => {", "TrayAction::ToggleMute");
    assert!(action.contains("match update_action(self.updater.is_some())"), "fork routes Check For Updates by updater state");
    assert!(action.contains("crate::updater::LATEST_PAGE"), "no updater: releases page");
    assert!(action.contains("self.settings_tab = SettingsTab::About;"), "updater on: Settings -> About");
}

#[test]
fn sidebar_keeps_upstream_voice_rows_and_one_ordered_thread_secondary_click() {
    let src = lf(SIDEBAR);
    assert!(src.contains("ChannelRow::VoicePart { all, .. } => {"), "upstream VoicePart row present");
    assert!(
        src.contains("ChannelRow::VoiceCategory { name, .. } => plain_header(ui, row_id.with(\"voice\"), t, name),"),
        "upstream VoiceCategory row present"
    );
    assert!(src.contains("ChannelRow::VoiceButton { all } => {"), "upstream VoiceButton row present");
    let arm = block(
        &src,
        "ChannelRow::Thread { id, name, .. } => {",
        "ChannelRow::Channel { id, name, kind, own, .. } => {",
    );
    assert!(arm.contains("let muted = self.store.row_muted(*id);"), "upstream row_muted");
    assert!(!arm.contains("channel_muted"), "old channel_muted stays out");
    assert!(arm.contains("let last = !threads.any(|(thread, row)| {"), "upstream last over threads");
    assert!(
        arm.contains("thread_row(ui, row_id, t, chosen, unread, muted, mentions, name, last, layout.height)"),
        "upstream thread_row signature"
    );
    assert_eq!(arm.matches("resp.secondary_clicked()").count(), 1, "one thread secondary_click handler");
    assert_eq!(arm.matches("channel_menu = resp.interact_pointer_pos().map(|p| (*id, p));").count(), 1, "one thread menu open site");
    let click = arm.find("if resp.clicked() {").expect("thread click selects");
    let secondary = arm.find("if resp.secondary_clicked() {").expect("thread right click opens menu");
    assert!(click < secondary, "fork order: primary click then secondary click");
}

#[test]
fn fork_merges_2026_12_30_entry_and_fork_notes_size() {
    assert!(FORK_NOTES.len() <= 32_000, "docs/fork-notes.md {} bytes <= 32000", FORK_NOTES.len());
    assert!(FORK_MERGES.len() <= 32_000, "docs/fork-merges.md {} bytes <= 32000", FORK_MERGES.len());
    let merges = lf(FORK_MERGES);
    let bullet = merges
        .lines()
        .find(|l| l.starts_with("- 2026-12-30 merge:"))
        .expect("2026-12-30 merge entry present");
    assert!(bullet.contains("`upstream/main` `98bfd4e2`"), "names the merged upstream commit");
    assert!(bullet.contains("RustCord 0.4.63"), "names the upstream version");
    for c in ["fdd7772b", "f579bacb", "483bff9d", "51f26f4d", "5df7f379", "015ad5ce", "98bfd4e2"] {
        assert!(bullet.contains(c), "lists upstream commit {c}");
    }
    assert!(bullet.contains("5 conflicted files (6 hunks)"), "states the conflict count");
    for f in ["`app.rs`", "`tray.rs`", "`ui/chat.rs`", "`ui/embeds.rs`", "`ui/sidebar.rs`"] {
        assert!(bullet.contains(f), "names conflicted file {f}");
    }
}

#[test]
fn fork_merges_sidebar_entry_does_not_claim_a_dropped_upstream_handler() {
    let merges = lf(FORK_MERGES);
    let bullet = merges
        .lines()
        .find(|l| l.starts_with("- 2026-12-30 merge:"))
        .expect("2026-12-30 merge entry present");
    assert!(
        !bullet.contains("upstream's in-arm copy dropped") && !bullet.contains("shared one kept"),
        "the 2026-12-30 sidebar conflict was click order: upstream 98bfd4e2 has one thread secondary_clicked handler in the same arm and no shared copy; the fork patch puts resp.clicked() before resp.secondary_clicked()"
    );
}
