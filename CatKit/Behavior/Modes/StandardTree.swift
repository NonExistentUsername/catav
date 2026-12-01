import Foundation

public extension ModeTree {
    /// The cat as it ships.
    ///
    ///     cat
    ///     ├─ dragged
    ///     ├─ asleep            (also Nap Now)
    ///     └─ awake
    ///        ├─ attending      coveringEyes · petting · breakNudge
    ///        ├─ typing
    ///        └─ resting        idle · drowsy
    ///
    /// Transitions are tried from the highest priority down; the first that applies and holds wins.
    static let standard = ModeTree(
        specs: [
            .cat, .awake, .attending, .resting,
            .dragged, .asleep, .typing, .idle, .drowsy, .petting, .coveringEyes, .breakNudge,
        ],
        transitions: [
            Transition(to: .dragged, when: IsDragged(), priority: .physical),
            Transition(from: [.asleep], to: .asleep, when: SleepDue(), priority: .safety + 50),   // stays asleep unless carried
            Transition(to: .coveringEyes, when: SecureInputWatched(), priority: .safety),
            Transition(to: .asleep, when: NapInForce(), priority: .command),   // Nap Now beats every mood
            Transition(to: .petting, when: StrokeLingers(), priority: .attention),
            Transition(to: .breakNudge, when: BreakDue(), priority: .wellbeing),
            Transition(to: .typing, when: KeyedRecently(), priority: .work),
            Transition(to: .asleep, when: SleepDue(), priority: .rest),
            Transition(to: .drowsy, when: IdleBeyondDrowsyDelay(), priority: .ambient),
            Transition(to: .idle, when: Always(), priority: .fallback),
        ])
}
