//! `CatKitTests/FactTests.swift`.

use catav_core::behavior::cat_brain::BrainConfig;
use catav_core::behavior::modes::brain_facts::{BrainFacts, Fact};

#[derive(Clone)]
struct Mood {
    level: i64,
}

impl Fact for Mood {
    fn initial() -> Mood {
        Mood { level: 0 }
    }
}

#[test]
fn module_facts_default_and_store() {
    let mut f = BrainFacts::new(BrainConfig::new(), 0.0);
    assert_eq!(f.fact::<Mood>().level, 0);
    let mut mood = f.fact::<Mood>();
    mood.level = 3;
    f.set_fact(mood);
    assert_eq!(f.fact::<Mood>().level, 3);
}
