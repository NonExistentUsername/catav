//! `Modules/Popcorn/WatchingVideo.swift`.

use super::popcorn_fact::Popcorn;
use crate::behavior::modes::mode::Mode;
use crate::behavior::modes::mode_tree::Entry;
use crate::behavior::modes::priority::Rank;
use crate::behavior::modes::strategies::When;

impl Entry {
    /// A viewing session has settled in (a few seconds of video, gaps allowed). Nap Now outranks it
    /// by priority, so this needn't check.
    pub fn watching_video() -> Entry {
        Entry::ranked(
            When::new("WatchingVideo", |f, t| f.fact::<Popcorn>().settled(t)),
            Rank::REST.above(&[Mode::ASLEEP]),
        )
    }
}
