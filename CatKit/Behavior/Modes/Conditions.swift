import Foundation

// The conditions of the standard transition table (see StandardTree.swift).

/// The person is carrying the cat (⌥-drag).
public struct IsDragged: Condition {
    public init() {}
    public func holds(_ f: BrainFacts, at t: TimeInterval) -> Bool { f.dragged }
}

/// Asleep is due: Nap Now is in force, or no input for the sleep delay (halved at bedtime).
/// (An expired nap request is cleared by `RequestsProjection.tick`.)
public struct SleepDue: Condition {
    public init() {}
    public func holds(_ f: BrainFacts, at t: TimeInterval) -> Bool {
        f.napAt != nil || t - f.lastInputAt >= f.config.sleepDelay * (f.bedtime ? 0.5 : 1)
    }
}

/// Nap Now is in force (an expired request is cleared by `RequestsProjection.tick`).
public struct NapInForce: Condition {
    public init() {}
    public func holds(_ f: BrainFacts, at t: TimeInterval) -> Bool { f.napAt != nil }
}

/// Secure Input is on (a password field has focus) and the keyboard is in use.
public struct SecureInputWatched: Condition {
    public init() {}
    public func holds(_ f: BrainFacts, at t: TimeInterval) -> Bool {
        f.secureOn && t - f.lastKeyboardAt < CatBrain.coverWindow
    }
}

/// A stroke over the cat lingers.
public struct StrokeLingers: Condition {
    public init() {}
    public func holds(_ f: BrainFacts, at t: TimeInterval) -> Bool { t < f.pettingUntil }
}

/// The break reminder is due or showing (its timers advance in `KeyboardProjection.tick`).
public struct BreakDue: Condition {
    public init() {}
    public func holds(_ f: BrainFacts, at t: TimeInterval) -> Bool {
        f.breaks.nudgeStart != nil
    }
}

/// A key came in within the typing window.
public struct KeyedRecently: Condition {
    public init() {}
    public func holds(_ f: BrainFacts, at t: TimeInterval) -> Bool { t - f.lastKeyAt < CatBrain.typingWindow }
}

/// No input for the drowsy delay: half the sleep delay, at most a minute (halved at bedtime).
public struct IdleBeyondDrowsyDelay: Condition {
    public init() {}
    public func holds(_ f: BrainFacts, at t: TimeInterval) -> Bool {
        t - f.lastInputAt >= min(60, f.config.sleepDelay / 2) * (f.bedtime ? 0.5 : 1)
    }
}

public struct Always: Condition {
    public init() {}
    public func holds(_ f: BrainFacts, at t: TimeInterval) -> Bool { true }
}
