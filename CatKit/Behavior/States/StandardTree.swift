import Foundation

public extension CatBehaviorTree {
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
    /// Transitions are tried top to bottom; the first that applies and holds wins.
    static let standard = CatBehaviorTree(
        states: [
            .cat, .awake, .attending, .resting,
            .dragged, .asleep, .typing, .idle, .drowsy, .petting, .coveringEyes, .breakNudge,
        ],
        transitions: [
            Transition(to: .dragged, when: IsDragged()),
            Transition(from: [.asleep], to: .asleep, when: SleepDue()),   // stay asleep
            Transition(to: .coveringEyes, when: SecureInputWatched()),
            Transition(to: .petting, when: StrokeLingers()),
            Transition(to: .breakNudge, when: BreakDue()),
            Transition(to: .typing, when: KeyedRecently()),
            Transition(to: .asleep, when: SleepDue()),
            Transition(to: .drowsy, when: IdleBeyondDrowsyDelay()),
            Transition(to: .idle, when: Always()),
        ])
}
