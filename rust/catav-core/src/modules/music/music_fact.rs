//! `Modules/Music/MusicFact.swift`.

use crate::behavior::modes::brain_facts::{BrainFacts, Fact};
use crate::behavior::senses::projection::Projection;
use crate::behavior::senses::stimulus::Stimulus;
use crate::modules::popcorn::popcorn_fact::Popcorn;

/// Which kinds of apps are playing sound, as the app's sensor sees them: booleans only (no app
/// names, no audio ever reaches the cat).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct AudioActivity {
    pub music_app: bool,
    pub browser: bool,
    pub microphone: bool,
}

impl AudioActivity {
    pub const NONE: AudioActivity = AudioActivity {
        music_app: false,
        browser: false,
        microphone: false,
    };

    /// Known music players, matched by bundle identifier.
    pub const MUSIC_APPS: [&'static str; 9] = [
        "com.apple.Music",
        "com.spotify.client",
        "com.tidal.desktop",
        "com.deezer.deezer-desktop",
        "com.amazon.music",
        "tv.plex.plexamp",
        "com.swinsian.Swinsian",
        "co.brushedtype.doppler-macos",
        "com.coppertino.Vox",
    ];

    /// Web browsers, matched by prefix so their helper processes count (Safari plays through
    /// WebKit's).
    pub const BROWSER_PREFIXES: [&'static str; 10] = [
        "com.apple.Safari",
        "com.apple.WebKit.GPU",
        "com.google.Chrome",
        "company.thebrowser.Browser",
        "org.mozilla.firefox",
        "com.microsoft.edgemac",
        "com.brave.Browser",
        "com.operasoftware.Opera",
        "com.vivaldi.Vivaldi",
        "com.kagi.kagimacOS",
    ];

    /// From the processes using audio now (bundle identifier, playing output, using input): which
    /// are playing sound, and whether any is using the microphone. `own` (Catav itself: the purr)
    /// is left out.
    pub fn classify(processes: &[(&str, bool, bool)], own: &str) -> AudioActivity {
        let mut a = AudioActivity::NONE;
        for &(bundle_id, output, input) in processes.iter().filter(|p| p.0 != own) {
            if input {
                a.microphone = true;
            }
            if !output {
                continue;
            }
            if Self::MUSIC_APPS.contains(&bundle_id) {
                a.music_app = true;
            }
            if Self::BROWSER_PREFIXES
                .iter()
                .any(|prefix| bundle_id.starts_with(prefix))
            {
                a.browser = true;
            }
        }
        a
    }
}

/// What's playing changed. Sent by the app on a change, only while the feature is on and the cat
/// is on screen.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct AudioActivityChanged {
    pub activity: AudioActivity,
}

impl Stimulus for AudioActivityChanged {}

/// Music is playing (since when), from the audio activity, the video sensor (Popcorn's fact) and
/// the microphone: a music app always counts; a browser only with no video and no call.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Music {
    pub activity: AudioActivity,
    pub since: Option<f64>,
}

impl Fact for Music {
    fn initial() -> Music {
        Music {
            activity: AudioActivity::NONE,
            since: None,
        }
    }
}

impl Music {
    /// How long music plays before the cat joins in.
    pub const SETTLE: f64 = 5.0;

    pub fn playing(&self, t: f64) -> bool {
        self.since.map(|s| t - s >= Self::SETTLE).unwrap_or(false)
    }
}

/// Keeps `Music`, re-checking each tick (a video can start or stop without a new audio reading).
#[derive(Clone, Copy, Debug)]
pub struct MusicProjection;

impl MusicProjection {
    fn update(facts: &mut BrainFacts, t: f64) {
        let mut m = facts.fact::<Music>();
        let a = m.activity;
        let on = a.music_app || (a.browser && !a.microphone && !facts.fact::<Popcorn>().video_on);
        if on && m.since.is_none() {
            m.since = Some(t);
        } else if !on {
            m.since = None;
        }
        if m != facts.fact::<Music>() {
            facts.set_fact(m);
        }
    }
}

impl Projection for MusicProjection {
    fn clone_box(&self) -> Box<dyn Projection> {
        Box::new(*self)
    }

    fn receive(&mut self, stimulus: &dyn Stimulus, facts: &mut BrainFacts, t: f64) {
        let Some(s) = stimulus.get::<AudioActivityChanged>() else {
            return;
        };
        let mut m = facts.fact::<Music>();
        m.activity = s.activity;
        facts.set_fact(m);
        Self::update(facts, t);
    }

    fn tick(&mut self, facts: &mut BrainFacts, t: f64) {
        Self::update(facts, t);
    }
}
