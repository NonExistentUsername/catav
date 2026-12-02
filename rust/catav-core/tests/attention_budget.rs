//! `CatKitTests/AttentionBudgetTests.swift`. The four whole-cat tests (`nudgingCat`) need
//! `TestCat` (Task 6) and Idle life's `earTwitch` clip (Task 8); they're ledgered for Task 8.

use catav_core::behavior::reactions::attention_budget::AttentionBudget;

#[test]
fn budget_refills_one_per_twenty_seconds_up_to_three() {
    let mut b = AttentionBudget::new();
    let spent: Vec<bool> = [0.0, 0.0, 0.0, 0.0, 19.9, 20.0]
        .iter()
        .map(|&t| b.spend(t))
        .collect();
    assert_eq!(spent, [true, true, true, false, false, true]);
    let mut later = AttentionBudget::new();
    for _ in 0..3 {
        later.spend(0.0);
    }
    let after_gap: Vec<bool> = (0..4).map(|_| later.spend(1_000.0)).collect();
    assert_eq!(after_gap, [true, true, true, false]);
}
