//! Unsent drafts that survive a restart, per account: the message box text of
//! each channel and its attached-but-unsent files (`drafts.json` plus a
//! `draft_files/` folder of copies of in-memory uploads, in the account's
//! config folder). See docs/fork-notes.md "Draft persistence".
//! Logs carry counts and ids only, never text or file contents.

use crate::app::{RustCord, Screen};
use crate::features::PendingUpload;
use discord::model::{Id, UploadData};
use serde::{Deserialize, Serialize};
use std::cell::Cell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Pictures up to this size come back into memory (for the preview).
const PREVIEW_CAP: u64 = 8 * 1024 * 1024;
const FILES_DIR: &str = "draft_files";
const FILE: &str = "drafts.json";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FileRef {
    pub name: String,
    pub path: PathBuf,
    pub size: u64,
    pub is_image: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DraftEntry {
    pub text: String,
    pub files: Vec<FileRef>,
}

/// Channel id (as a string) to its draft.
pub type DraftMap = BTreeMap<String, DraftEntry>;

/// What the debounce compares: text and upload ids per channel.
type Snap = BTreeMap<Id, (String, Vec<String>)>;

#[derive(Default)]
pub struct DraftSync {
    /// Something changed (since when).
    pub dirty: Cell<Option<Instant>>,
    seen: Snap,
    /// The JSON last written (None = no file).
    written: Option<String>,
    /// The account whose file was loaded; nothing is saved before that.
    restored_for: Option<Id>,
    /// upload uri -> the copy we made of its bytes.
    copies: HashMap<String, PathBuf>,
    /// Disk copies of sent/removed uploads: a send may still be reading them, so they go 60 s later.
    later: Vec<(PathBuf, Instant)>,
}

impl DraftSync {
    /// Forget the loaded account (its session is gone); copies stay on disk.
    pub fn unload(&mut self) {
        self.restored_for = None;
        self.seen.clear();
        self.written = None;
        self.copies.clear();
        self.later.clear();
        self.dirty.set(None);
    }
}

/// What reading drafts.json gave: no file, a map, or a file we can't use
/// (then nothing may be swept or overwritten).
#[derive(Debug, PartialEq)]
pub enum Loaded {
    Missing,
    Map(DraftMap),
    Bad(String),
}

pub fn classify(read: std::io::Result<String>) -> Loaded {
    match read {
        Ok(s) => serde_json::from_str::<DraftMap>(&s).map(Loaded::Map).unwrap_or_else(|e| Loaded::Bad(e.to_string())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Loaded::Missing,
        Err(e) => Loaded::Bad(e.to_string()),
    }
}

/// A copy we made (under draft_files/), as opposed to the user's own file.
pub fn is_ours(path: &Path, files_dir: &Path) -> bool {
    path.starts_with(files_dir)
}

/// None when nothing is left to keep (the file is deleted then).
pub fn to_json(map: &DraftMap) -> Option<String> {
    let live: DraftMap = map.iter().filter(|(_, e)| !e.text.is_empty() || !e.files.is_empty()).map(|(k, v)| (k.clone(), v.clone())).collect();
    if live.is_empty() {
        return None;
    }
    serde_json::to_string(&live).ok()
}

/// A file name safe on every OS and short.
pub fn sanitize(name: &str) -> String {
    let s: String = name.chars().map(|c| if c.is_alphanumeric() || matches!(c, '.' | '-' | '_') { c } else { '_' }).take(80).collect();
    let s = s.trim_start_matches('.').to_string();
    if s.is_empty() { "file".into() } else { s }
}

/// Drop files that are gone and entries left empty; returns how many files went.
pub fn prune_missing(map: &mut DraftMap, exists: impl Fn(&Path) -> bool) -> usize {
    let mut gone = 0;
    for e in map.values_mut() {
        let before = e.files.len();
        e.files.retain(|f| exists(&f.path));
        gone += before - e.files.len();
    }
    map.retain(|_, e| !e.text.is_empty() || !e.files.is_empty());
    gone
}

/// Put restored text only where the box is empty; returns the channels set.
pub fn merge_text(restored: &DraftMap, drafts: &mut HashMap<Id, String>) -> Vec<Id> {
    let mut set = Vec::new();
    for (k, e) in restored {
        let Ok(n) = k.parse::<u64>() else { continue };
        let ch = Id(n);
        if e.text.is_empty() || drafts.get(&ch).is_some_and(|t| !t.is_empty()) {
            continue;
        }
        drafts.insert(ch, e.text.clone());
        set.push(ch);
    }
    set
}

/// Files in `draft_files/` that drafts.json doesn't name.
pub fn orphans(listed: &[PathBuf], map: &DraftMap) -> Vec<PathBuf> {
    let used: HashSet<&Path> = map.values().flat_map(|e| e.files.iter().map(|f| f.path.as_path())).collect();
    listed.iter().filter(|p| !used.contains(p.as_path())).cloned().collect()
}

/// `message.txt`, else the first free `message_2.txt`, `message_3.txt`, ...
pub fn next_message_name<S: AsRef<str>>(taken: &[S]) -> String {
    let used = |n: &str| taken.iter().any(|t| t.as_ref() == n);
    let mut name = "message.txt".to_string();
    let mut i = 2;
    while used(&name) {
        name = format!("message_{i}.txt");
        i += 1;
    }
    name
}

fn unique() -> String {
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    format!("{ms}-{}", N.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
}

fn write_atomic(file: &Path, s: &str) -> std::io::Result<()> {
    let tmp = file.with_extension("json.tmp");
    std::fs::write(&tmp, s)?;
    std::fs::rename(&tmp, file)
}

impl RustCord {
    /// Like save_nav: not for the demo, other screens or test windows.
    fn drafts_active(&self) -> bool {
        let test_window = std::env::var_os("RUSTCORD_KEEP_OTHERS").is_some() && crate::diagnostics::dev_var_os("RUSTCORD_DEV_NAV").is_none();
        !(self.demo || self.screen != Screen::Main || test_window)
    }

    fn drafts_snapshot(&self) -> Snap {
        let mut s = Snap::new();
        for (&ch, t) in &self.drafts {
            if !t.is_empty() {
                s.entry(ch).or_default().0 = t.clone();
            }
        }
        for (&ch, l) in &self.uploads {
            if !l.is_empty() {
                s.entry(ch).or_default().1 = l.iter().map(|u| u.uri.clone()).collect();
            }
        }
        s
    }

    /// Every frame: load once the account is known, then write 1.5 s after the last change.
    pub fn tick_drafts(&mut self) {
        if !self.drafts_active() {
            return;
        }
        let Some(acc) = self.account else { return };
        if self.draft_sync.restored_for != Some(acc) {
            self.restore_drafts(acc);
            return;
        }
        self.sweep_later();
        let snap = self.drafts_snapshot();
        if snap != self.draft_sync.seen {
            self.draft_sync.seen = snap;
            self.draft_sync.dirty.set(Some(Instant::now()));
        }
        if self.draft_sync.dirty.get().is_some_and(|t| t.elapsed() > Duration::from_millis(1500)) {
            self.save_drafts();
        }
    }

    pub fn save_drafts(&mut self) {
        self.draft_sync.dirty.set(None);
        let Some(acc) = self.account else { return };
        if !self.drafts_active() || self.draft_sync.restored_for != Some(acc) {
            return;
        }
        let Some(dir) = crate::accounts::config_folder(acc) else { return };
        let files_dir = dir.join(FILES_DIR);
        let mut map = DraftMap::new();
        for (ch, t) in &self.drafts {
            if !t.is_empty() {
                map.entry(ch.0.to_string()).or_default().text = t.clone();
            }
        }
        let mut live = HashSet::new();
        for (ch, list) in &self.uploads {
            for u in list {
                live.insert(u.uri.clone());
                let path = match &u.data {
                    UploadData::Disk(p) => p.clone(),
                    UploadData::Memory(_) | UploadData::Temporary(_) => {
                        if let Some(p) = self.draft_sync.copies.get(&u.uri) {
                            p.clone()
                        } else {
                            let bytes = match &u.data {
                                UploadData::Memory(bytes) => Ok(bytes.to_vec()),
                                UploadData::Temporary(t) => std::fs::read(t.path()),
                                UploadData::Disk(_) => unreachable!(),
                            };
                            let bytes = match bytes {
                                Ok(b) => b,
                                Err(e) => {
                                    log::error!("op=drafts_copy channel={ch} bytes={} error={e} action=file_not_kept", u.size);
                                    continue;
                                }
                            };
                            let p = files_dir.join(format!("{}-{}-{}", ch.0, unique(), sanitize(&u.name)));
                            let r = std::fs::create_dir_all(&files_dir).and_then(|_| std::fs::write(&p, &bytes));
                            if let Err(e) = r {
                                log::error!("op=drafts_copy channel={ch} bytes={} error={e} action=file_not_kept", bytes.len());
                                continue;
                            }
                            self.draft_sync.copies.insert(u.uri.clone(), p.clone());
                            p
                        }
                    }
                };
                map.entry(ch.0.to_string()).or_default().files.push(FileRef { name: u.name.clone(), path, size: u.size, is_image: u.is_image });
            }
        }
        let json = to_json(&map);
        if json != self.draft_sync.written {
            let file = dir.join(FILE);
            let r = match &json {
                Some(s) => std::fs::create_dir_all(&dir).and_then(|_| write_atomic(&file, s)),
                None => match std::fs::remove_file(&file) {
                    Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
                    _ => Ok(()),
                },
            };
            match r {
                Ok(()) => {
                    log::info!("op=drafts_save account={acc} channels={} files={}", map.len(), map.values().map(|e| e.files.len()).sum::<usize>());
                    self.draft_sync.written = json;
                }
                Err(e) => log::error!("op=drafts_save account={acc} error={e} action=retry_on_next_change"),
            }
        }
        // Copies of uploads that were sent or removed go 60 s later (a send may still read them).
        let gone: Vec<String> = self.draft_sync.copies.keys().filter(|k| !live.contains(*k)).cloned().collect();
        for k in gone {
            if let Some(p) = self.draft_sync.copies.remove(&k) {
                self.draft_sync.later.push((p, Instant::now()));
            }
        }
    }

    fn sweep_later(&mut self) {
        let due = |t: &Instant| t.elapsed() > Duration::from_secs(60);
        if !self.draft_sync.later.iter().any(|(_, t)| due(t)) {
            return;
        }
        for (p, _) in self.draft_sync.later.extract_if(.., |(_, t)| due(t)) {
            match std::fs::remove_file(&p) {
                Ok(()) => log::info!("op=drafts_copy_delete reason=upload_gone"),
                Err(e) => log::error!("op=drafts_copy_delete error={e} action=orphan_swept_at_next_start"),
            }
        }
    }

    fn restore_drafts(&mut self, acc: Id) {
        self.draft_sync.restored_for = Some(acc);
        let Some(dir) = crate::accounts::config_folder(acc) else { return };
        let files_dir = dir.join(FILES_DIR);
        let (mut map, sweep) = match classify(std::fs::read_to_string(dir.join(FILE))) {
            Loaded::Missing => (DraftMap::new(), true),
            Loaded::Map(m) => (m, true),
            Loaded::Bad(e) => {
                let bad = dir.join("drafts.json.bad");
                let moved = std::fs::rename(dir.join(FILE), &bad).is_ok();
                log::error!("op=drafts_load account={acc} error={e} moved_to_bad={moved} action=start_empty_keep_draft_files");
                (DraftMap::new(), false)
            }
        };
        let gone = prune_missing(&mut map, |p| p.exists());
        if gone > 0 {
            log::info!("op=drafts_prune account={acc} missing_files={gone}");
        }
        if let Ok(rd) = std::fs::read_dir(&files_dir).map_err(|_| ()).and_then(|rd| if sweep { Ok(rd) } else { Err(()) }) {
            // Copies of uploads still attached (not yet in drafts.json) stay.
            let live: HashSet<&PathBuf> = self.draft_sync.copies.values().collect();
            let listed: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| !live.contains(p)).collect();
            for p in orphans(&listed, &map) {
                match std::fs::remove_file(&p) {
                    Ok(()) => log::info!("op=drafts_orphan_delete account={acc}"),
                    Err(e) => log::error!("op=drafts_orphan_delete account={acc} error={e} action=skip"),
                }
            }
        }
        let texts = merge_text(&map, &mut self.drafts);
        let mut files = 0;
        for (k, e) in &map {
            let Ok(n) = k.parse::<u64>() else { continue };
            let ch = Id(n);
            if e.files.is_empty() || self.uploads.get(&ch).is_some_and(|l| !l.is_empty()) {
                continue;
            }
            let mut list = Vec::new();
            for f in &e.files {
                static C: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
                let uri = format!("bytes://upload/d{}/{}", C.fetch_add(1, std::sync::atomic::Ordering::Relaxed), f.name);
                let ours = is_ours(&f.path, &files_dir);
                let data = if f.is_image && f.size <= PREVIEW_CAP {
                    match std::fs::read(&f.path) {
                        Ok(b) => UploadData::Memory(b.into()),
                        Err(e) => {
                            log::error!("op=drafts_read channel={ch} error={e} action=file_skipped");
                            continue;
                        }
                    }
                } else {
                    UploadData::Disk(f.path.clone())
                };
                if ours {
                    self.draft_sync.copies.insert(uri.clone(), f.path.clone());
                }
                list.push(PendingUpload { name: f.name.clone(), description: String::new(), spoiler: f.name.starts_with("SPOILER_"), anonymise: None, data, size: f.size, is_image: f.is_image, uri });
            }
            files += list.len();
            if !list.is_empty() {
                self.uploads.insert(ch, list);
            }
        }
        self.draft_sync.seen = self.drafts_snapshot();
        log::info!("op=drafts_restore account={acc} text_channels={} files={files}", texts.len());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(text: &str, paths: &[&str]) -> DraftEntry {
        DraftEntry { text: text.into(), files: paths.iter().map(|p| FileRef { name: "a".into(), path: PathBuf::from(p), size: 1, is_image: false }).collect() }
    }

    #[test]
    fn json_roundtrip_and_empty() {
        let mut m = DraftMap::new();
        m.insert("5".into(), entry("hi", &["/x/a"]));
        m.insert("6".into(), entry("", &[]));
        let back = match classify(Ok(to_json(&m).unwrap())) { Loaded::Map(m) => m, o => panic!("{o:?}") };
        assert_eq!(back.len(), 1);
        assert_eq!(back["5"], entry("hi", &["/x/a"]));
        assert!(to_json(&DraftMap::new()).is_none());
        assert!(matches!(classify(Ok("not json".into())), Loaded::Bad(_)));
    }

    #[test]
    fn classify_missing_vs_bad() {
        let nf = std::io::Error::from(std::io::ErrorKind::NotFound);
        assert_eq!(classify(Err(nf)), Loaded::Missing);
        let denied = std::io::Error::from(std::io::ErrorKind::PermissionDenied);
        assert!(matches!(classify(Err(denied)), Loaded::Bad(_)));
        assert!(matches!(classify(Ok("{\"1\":".into())), Loaded::Bad(_)));
    }

    #[test]
    fn ours_is_under_draft_files() {
        let d = Path::new("/a/draft_files");
        assert!(is_ours(&d.join("1-x"), d));
        assert!(!is_ours(Path::new("/home/me/pic.png"), d));
    }

    #[test]
    fn message_name_picking() {
        assert_eq!(next_message_name::<&str>(&[]), "message.txt");
        assert_eq!(next_message_name(&["a.png", "notes.txt"]), "message.txt");
        assert_eq!(next_message_name(&["message.txt"]), "message_2.txt");
        assert_eq!(next_message_name(&["message.txt", "message_3.txt"]), "message_2.txt");
        assert_eq!(next_message_name(&["message.txt", "message_2.txt", "x"]), "message_3.txt");
    }

    #[test]
    fn sanitize_names() {
        assert_eq!(sanitize("a/b:c d.png"), "a_b_c_d.png");
        assert_eq!(sanitize("..."), "file");
        assert_eq!(sanitize(&"x".repeat(200)).len(), 80);
    }

    #[test]
    fn merge_only_into_empty_slots() {
        let mut m = DraftMap::new();
        m.insert("1".into(), entry("old1", &[]));
        m.insert("2".into(), entry("old2", &[]));
        m.insert("3".into(), entry("old3", &[]));
        let mut d = HashMap::new();
        d.insert(Id(1), "typed".to_string());
        d.insert(Id(2), String::new());
        let set = merge_text(&m, &mut d);
        assert_eq!(set, vec![Id(2), Id(3)]);
        assert_eq!(d[&Id(1)], "typed");
        assert_eq!(d[&Id(2)], "old2");
        assert_eq!(d[&Id(3)], "old3");
    }

    #[test]
    fn prune_and_orphans() {
        let mut m = DraftMap::new();
        m.insert("1".into(), entry("", &["/gone"]));
        m.insert("2".into(), entry("t", &["/gone", "/here"]));
        let n = prune_missing(&mut m, |p| p == Path::new("/here"));
        assert_eq!(n, 2);
        assert!(!m.contains_key("1"));
        assert_eq!(m["2"].files.len(), 1);
        let listed = vec![PathBuf::from("/here"), PathBuf::from("/stray")];
        assert_eq!(orphans(&listed, &m), vec![PathBuf::from("/stray")]);
    }

    #[test]
    fn write_atomic_replaces() {
        let dir = std::env::temp_dir().join(format!("rustcord-drafts-test-{}", unique()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join(FILE);
        write_atomic(&f, "{}").unwrap();
        write_atomic(&f, "{\"1\":{}}").unwrap();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "{\"1\":{}}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
