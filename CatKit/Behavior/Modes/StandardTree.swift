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
    /// Each mode lists its own entries; they are tried from the highest priority down, and the first
    /// that applies and holds wins.
    static let standard = ModeTree(specs: [
        .cat, .awake, .attending, .resting,
        .dragged, .asleep, .typing, .idle, .drowsy, .petting, .coveringEyes, .breakNudge,
    ])
}
