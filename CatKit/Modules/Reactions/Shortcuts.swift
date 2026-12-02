import Foundation

/// What the shortcut reactions remember: the copied chip, the last stamp, a key held down, the last
/// letter typed in Caps Lock. Kept by `ShortcutsProjection`; the rules decide from the same state
/// (as it was before the key), so a rule's gesture and the fact always agree.
public struct Shortcuts: Fact, Equatable {
    /// The last ⌘C or ⌘X (refreshed on each); cleared by a ⌘V that pats the chip down.
    public var copiedAt: TimeInterval?
    /// The last pickup the cat played.
    public var pickedUpAt: TimeInterval?
    /// The chip in the paw since this pickup (nil: none held; a paste puts it down).
    public var chipSince: TimeInterval?
    /// The last pat (a chip patted down or a small pat), for its rate.
    public var pattedAt: TimeInterval?
    /// The last ⌘V that patted the chip down.
    public var pastedAt: TimeInterval?
    public var stampedAt: TimeInterval?
    /// The key last pressed, and when it started auto-repeating (cleared by its key-up or another key).
    public var heldKey: KeyCode?
    public var repeatingSince: TimeInterval?
    public var leanedAt: TimeInterval?
    /// True for exactly the tick a lean begins.
    public var leanNow = false
    public var lastCapsLetterAt: TimeInterval?
    public static let initial = Shortcuts()

    /// How long the cat holds a copied chip.
    public static let hold: TimeInterval = 60
    static let pickupGap: TimeInterval = 3, patGap: TimeInterval = 3, stampGap: TimeInterval = 10
    static let leanAfter: TimeInterval = 1, leanGap: TimeInterval = 600, burstGap: TimeInterval = 5

    /// A chip is in the paw: picked up, not yet patted down, within a minute of the last copy.
    public func holdingChip(at t: TimeInterval) -> Bool {
        guard chipSince != nil, let c = copiedAt else { return false }
        return t - c < Self.hold
    }
    /// A copy picks up a chip: none held already, and 3 s since the last pickup.
    func picksUp(at t: TimeInterval) -> Bool {
        !holdingChip(at: t) && (pickedUpAt.map { t - $0 >= Self.pickupGap } ?? true)
    }
    /// A paste with no chip gives a small pat, at most every 3 s.
    func pats(at t: TimeInterval) -> Bool { pattedAt.map { t - $0 >= Self.patGap } ?? true }
    func stamps(at t: TimeInterval) -> Bool { stampedAt.map { t - $0 >= Self.stampGap } ?? true }
    func shouts(at t: TimeInterval) -> Bool { lastCapsLetterAt.map { t - $0 > Self.burstGap } ?? true }

    static let letters: Set<KeyCode> = [.a, .b, .c, .d, .e, .f, .g, .h, .i, .j, .k, .l, .m, .n, .o, .p, .q, .r, .s,
                                        .t, .u, .v, .w, .x, .y, .z]
}

/// A shortcut as the reactions see it.
enum Shortcut {
    case copy, paste, save, capsLetter, other

    init(_ key: KeyInput) {
        guard key.kind == .down, !key.isRepeat else { self = .other; return }
        if key.modifiers.contains(.command) {
            switch key.code {
            case .c, .x: self = .copy
            case .v: self = .paste
            case .s: self = .save
            default: self = .other
            }
        } else if key.modifiers.contains(.capsLock), Shortcuts.letters.contains(key.code) {
            self = .capsLetter
        } else {
            self = .other
        }
    }
}

/// Keeps `Shortcuts`. Each option off, its part stands still.
public struct ShortcutsProjection: Projection {
    public init() {}

    public func receive(_ stimulus: any Stimulus, _ facts: inout BrainFacts, at t: TimeInterval) {
        guard let key = stimulus as? KeyInput else { return }
        let m = facts.config.modules
        var s = facts[Shortcuts.self]
        switch Shortcut(key) {
        case .copy where m[ReactionsModule.copyPaste]:
            if s.picksUp(at: t) {
                s.pickedUpAt = t
                s.chipSince = t
            }
            s.copiedAt = t
        case .paste where m[ReactionsModule.copyPaste]:
            if s.holdingChip(at: t) {
                s.pastedAt = t
                s.pattedAt = t
                s.copiedAt = nil
                s.chipSince = nil
            } else if s.pats(at: t) {
                s.pattedAt = t
            }
        case .save where m[ReactionsModule.save]:
            if s.stamps(at: t) { s.stampedAt = t }
        case .capsLetter where m[ReactionsModule.capsLock]:
            s.lastCapsLetterAt = t
        default: break
        }
        switch key.kind {
        case .down where !key.isRepeat:
            s.heldKey = key.code
            s.repeatingSince = nil
        case .down where key.code == s.heldKey && s.repeatingSince == nil:
            s.repeatingSince = t
        case .up where key.code == s.heldKey:
            s.heldKey = nil
            s.repeatingSince = nil
        default: break
        }
        if s != facts[Shortcuts.self] { facts[Shortcuts.self] = s }
    }

    public func tick(_ facts: inout BrainFacts, at t: TimeInterval) {
        var s = facts[Shortcuts.self]
        s.leanNow = false
        if facts.config.modules[ReactionsModule.heldKey], let since = s.repeatingSince, t - since >= Shortcuts.leanAfter,
           s.leanedAt.map({ t - $0 > Shortcuts.leanGap }) ?? true {
            s.leanNow = true
            s.leanedAt = t
        }
        if s != facts[Shortcuts.self] { facts[Shortcuts.self] = s }
    }
}
