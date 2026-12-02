//! `CatKitTests/RankTests.swift`: moods ranked by relation; a mood says what it beats and
//! yields to, and the tree numbers them.

use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::catalog_builder::CatalogBuilder;
use catav_core::behavior::modes::mode::Mode;
use catav_core::behavior::modes::mode_tree::{ModeSpec, ModeTree, Transition};
use catav_core::behavior::modes::priority::{Priority, Rank};
use catav_core::behavior::modes::strategies::When;
use catav_core::behavior::module::ModuleID;
use std::collections::HashMap;

const X: Mode = Mode::new("x");
const Y: Mode = Mode::new("y");
const Z: Mode = Mode::new("z");

fn specs() -> Vec<ModeSpec> {
    vec![
        ModeSpec::new(Mode::CAT),
        ModeSpec::new(X).with_parent(Mode::CAT),
        ModeSpec::new(Y).with_parent(Mode::CAT),
        ModeSpec::new(Z).with_parent(Mode::CAT),
    ]
}

fn never() -> When {
    When::new("never", |_, _| false)
}

fn to(m: Mode, rank: Rank) -> Transition {
    Transition::ranked(m, never(), rank)
}

fn problems(t: &[Transition]) -> Vec<String> {
    ModeTree::problems(&specs(), t)
}

fn priorities(t: Vec<Transition>) -> HashMap<&'static str, i64> {
    ModeTree::new(specs(), t)
        .transitions()
        .iter()
        .map(|x| (x.to.name(), x.priority.value))
        .collect()
}

#[test]
fn relations_order_a_band() {
    let t = vec![
        to(X, Rank::AMBIENT.above(&[Y])),
        to(Y, Rank::AMBIENT.above(&[Z])),
        to(Z, Rank::new(Priority::AMBIENT)),
    ];
    assert!(problems(&t).is_empty());
    assert_eq!(
        priorities(t),
        HashMap::from([("z", 300), ("y", 310), ("x", 320)])
    );
}

#[test]
fn an_unordered_pair_is_reported() {
    assert_eq!(
        problems(&[
            to(X, Rank::new(Priority::AMBIENT)),
            to(Y, Rank::new(Priority::AMBIENT))
        ]),
        vec!["x and y (band 300): say which wins"]
    );
}

#[test]
fn a_cycle_is_reported() {
    assert_eq!(
        problems(&[
            to(X, Rank::AMBIENT.above(&[Y])),
            to(Y, Rank::AMBIENT.above(&[X]))
        ]),
        vec!["ranks cycle in band 300 through x"]
    );
}

#[test]
fn a_relation_to_an_absent_entry_is_reported() {
    // y is a mode of this tree but has no ranked entry in band 300 (its entry is in another band).
    assert_eq!(
        problems(&[
            to(X, Rank::AMBIENT.above(&[Y])),
            to(Y, Rank::new(Priority::REST))
        ]),
        vec!["x ranks against y, which has no entry in band 300"]
    );
}

#[test]
fn ranks_live_beside_fixed_numbers() {
    let t = vec![
        to(X, Rank::new(Priority::AMBIENT)),
        Transition::new(Y, never(), Priority::AMBIENT - 40),
    ];
    assert!(problems(&t).is_empty());
    assert_eq!(priorities(t), HashMap::from([("x", 300), ("y", 260)]));
}

/// A fixed number among a band's ranked entries would silently move as the band's numbering
/// changes (a new entry, a new relation): it's reported.
#[test]
fn a_fixed_number_among_ranked_entries_is_reported() {
    let t = vec![
        to(X, Rank::new(Priority::AMBIENT)),
        Transition::new(Y, never(), Priority::AMBIENT + 35),
    ];
    assert_eq!(
        problems(&t),
        vec!["y has a fixed priority 335 among band 300's ranked entries: rank it instead"]
    );
}

/// A catalog without a feature still orders the rest: relations to its absent moods are moot.
/// (With only the core module it holds trivially; it gains its meaning as Tasks 8–10 add modules.)
#[test]
fn switches_do_not_reorder() {
    // ModuleID::POPCORN, ROUTINES (Task 9), NEW_YEAR (Task 10); their modes likewise.
    const POPCORN: ModuleID = ModuleID::new("popcorn");
    const ROUTINES: ModuleID = ModuleID::new("routines");
    const NEW_YEAR: ModuleID = ModuleID::new("newYear");
    const ROUTINE: Mode = Mode::new("routine");
    const WATCHING_VIDEO: Mode = Mode::new("watchingVideo");
    const NEW_YEARS_EVE: Mode = Mode::new("newYearsEve");
    for absent in [POPCORN, ROUTINES, NEW_YEAR] {
        let modules: Vec<_> = BehaviorCatalog::standard_modules()
            .into_iter()
            .filter(|m| m.id() != absent)
            .collect();
        assert!(
            CatalogBuilder::problems(&modules).is_empty(),
            "without {absent}"
        );
        let watched = [Mode::ASLEEP, ROUTINE, WATCHING_VIDEO, NEW_YEARS_EVE];
        let order: Vec<Mode> = CatalogBuilder::build(modules)
            .modes()
            .transitions()
            .iter()
            .map(|t| t.to)
            .filter(|m| watched.contains(m))
            .collect();
        let expected = [
            Mode::ASLEEP,
            Mode::ASLEEP,
            NEW_YEARS_EVE,
            WATCHING_VIDEO,
            ROUTINE,
            Mode::ASLEEP,
        ];
        let expected: Vec<Mode> = expected.into_iter().filter(|m| order.contains(m)).collect();
        assert_eq!(order, expected, "without {absent}");
    }
}

#[test]
#[ignore = "needs sleep, petting, breakReminders, dozing, popcorn, routines, newYear, battery, music (Task 10)"]
fn the_standard_order_is_kept() {
    // The modes of Tasks 9 and 10, by name.
    let m = Mode::new;
    let expected = vec![
        Mode::DRAGGED,
        Mode::ASLEEP,
        Mode::COVERING_EYES,
        Mode::ASLEEP,
        Mode::PETTING,
        Mode::BREAK_NUDGE,
        m("dozingAtKeys"),
        Mode::TYPING,
        m("newYearsEve"),
        m("watchingVideo"),
        m("routine"),
        Mode::ASLEEP,
        m("batteryFlat"),
        m("listeningWithHeadphones"),
        m("listening"),
        Mode::DROWSY,
        m("batteryLow"),
        Mode::IDLE,
    ];
    assert_eq!(
        BehaviorCatalog::standard()
            .modes()
            .transitions()
            .iter()
            .map(|t| t.to)
            .collect::<Vec<_>>(),
        expected
    );
}
