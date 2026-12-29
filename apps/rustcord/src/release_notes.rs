//! What the "What's New" window (`ui::whats_new`) says about this version.
//!
//! Rewritten for every release, betas too, in the commit that raises the
//! version (a test fails until it is). Keep it short: the three to six changes
//! people will notice, one plain sentence each. Everything else, and who made
//! it, belongs in the release notes on GitHub, which the window links to.
//!
//! The texts go through `i18n::tr`: with an entry in `i18n/<locale>.json` they
//! are shown in that language, and in English without one.

/// The headings of Discord's change logs, each in its colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)] // (Not every release has all of them.)
pub enum Kind {
    New,
    Improved,
    Fixed,
}

pub struct Section {
    pub kind: Kind,
    /// Each change: what it is, and a sentence about it.
    pub changes: &'static [(&'static str, &'static str)],
}

pub struct ReleaseNotes {
    /// The version they are for: with any other one running, nothing shows.
    pub version: &'static str,
    /// The release day: year, month, day.
    pub date: (i32, u32, u32),
    pub sections: &'static [Section],
}

pub const NOTES: ReleaseNotes = ReleaseNotes {
    version: "0.4.63",
    date: (2026, 12, 29),
    sections: &[
        Section {
            kind: Kind::Improved,
            changes: &[
                ("A security update for your account.", "RustCord now writes its requests to Discord the way a browser does."),
                ("The same device after every restart.", "Discord now recognises your device after a restart or an update, instead of seeing a new one each time."),
                ("Fewer requests to Discord.", "RustCord waits as long as Discord asks it to, and no longer repeats a failed request again and again."),
            ],
        },
        Section {
            kind: Kind::Fixed,
            changes: &[
                ("Emoji in names and messages.", "You can now select and delete them like any other character, even at the very start."),
                ("Mentions inside formatting.", "@everyone and other mentions now also work in spoilers and in bold or italic text."),
                ("Spotify status.", "A song that stopped while you were offline no longer stays in your status."),
            ],
        },
    ],
};

#[cfg(test)]
mod tests {
    use super::*;

    /// A new version comes with its own notes.
    #[test]
    fn they_are_this_versions() {
        assert_eq!(NOTES.version, env!("CARGO_PKG_VERSION"), "write what's new in this version in release_notes.rs");
        let (year, month, day) = NOTES.date;
        assert!(chrono::NaiveDate::from_ymd_opt(year, month, day).is_some());
    }

    #[test]
    fn they_stay_short() {
        let changes = || NOTES.sections.iter().flat_map(|s| s.changes);
        assert!((1..=7).contains(&changes().count()), "only the most important changes");
        for (what, about) in changes() {
            assert!(!what.is_empty() && what.len() <= 50, "{what}");
            assert!(about.len() <= 120, "{about}");
        }
    }
}
