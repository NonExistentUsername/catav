import Foundation

/// ⌘C or ⌘X: the cat picks up a glowing chip (none already held; at most once every 3 s); ⌘V pats it
/// down, or gives a small pat with nothing held (at most every 3 s).
public struct CopyPasteRule: ReactionRule {
    public init() {}
    public var gestures: [Gesture] { [.pickUpChip, .patChip, .smallPat] }
    public func react(to stimulus: any Stimulus, _ facts: BrainFacts, at t: TimeInterval) -> Gesture? {
        guard let key = stimulus as? KeyInput, facts.config.modules[ReactionsModule.copyPaste] else { return nil }
        let s = facts[Shortcuts.self]
        switch Shortcut(key) {
        case .copy: return s.picksUp(at: t) ? .pickUpChip : nil
        case .paste: return s.holdingChip(at: t) ? .patChip : (s.pats(at: t) ? .smallPat : nil)
        default: return nil
        }
    }
}

/// ⌘S: a paw stamp on the keyboard's edge, at most once every 10 s.
public struct SaveRule: ReactionRule {
    public init() {}
    public var gestures: [Gesture] { [.saveStamp] }
    public func react(to stimulus: any Stimulus, _ facts: BrainFacts, at t: TimeInterval) -> Gesture? {
        guard let key = stimulus as? KeyInput, facts.config.modules[ReactionsModule.save],
              case .save = Shortcut(key), facts[Shortcuts.self].stamps(at: t) else { return nil }
        return .saveStamp
    }
}

/// A key auto-repeating for a second: the cat leans on it (at most once every 10 minutes).
public struct HeldKeyRule: ReactionRule {
    public init() {}
    public var gestures: [Gesture] { [.leanOnKey] }
    public func tick(_ facts: BrainFacts, at t: TimeInterval) -> Gesture? {
        facts[Shortcuts.self].leanNow ? .leanOnKey : nil
    }
}

/// Letters in Caps Lock: "why are we shouting?", once per burst (again after 5 s without letters).
public struct CapsShoutRule: ReactionRule {
    public init() {}
    public var gestures: [Gesture] { [.capsShout] }
    public func react(to stimulus: any Stimulus, _ facts: BrainFacts, at t: TimeInterval) -> Gesture? {
        guard let key = stimulus as? KeyInput, facts.config.modules[ReactionsModule.capsLock],
              case .capsLetter = Shortcut(key), facts[Shortcuts.self].shouts(at: t) else { return nil }
        return .capsShout
    }
}
