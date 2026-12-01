import Foundation

// The conditions of the standard transition table (see StandardTree.swift).

/// The person is carrying the cat (⌥-drag).
public struct IsDragged: TransitionGuard {
    public init() {}
    public func holds(_ f: inout BrainFacts, at t: TimeInterval) -> Bool { f.dragged }
}

/// Asleep is due: Nap Now is in force, or no input for the sleep delay (halved at bedtime).
/// A nap request ends (and is forgotten) once a key, a keyboard event or a stroke follows it.
public struct SleepDue: TransitionGuard {
    public init() {}
    public func holds(_ f: inout BrainFacts, at t: TimeInterval) -> Bool {
        let napping = f.napAt.map { f.lastKeyAt <= $0 && f.lastStrokeAt <= $0 && f.lastKeyboardAt <= $0 } ?? false
        if !napping { f.napAt = nil }
        return napping || t - f.lastInputAt >= f.config.sleepDelay * (f.bedtime ? 0.5 : 1)
    }
}

/// Secure Input is on (a password field has focus) and the keyboard is in use.
public struct SecureInputWatched: TransitionGuard {
    public init() {}
    public func holds(_ f: inout BrainFacts, at t: TimeInterval) -> Bool {
        f.secureOn && t - f.lastKeyboardAt < CatBrain.coverWindow
    }
}

/// A stroke over the cat lingers.
public struct StrokeLingers: TransitionGuard {
    public init() {}
    public func holds(_ f: inout BrainFacts, at t: TimeInterval) -> Bool { t < f.pettingUntil }
}

/// The break reminder is due or showing. Advances the reminder's timers, so it must be evaluated
/// exactly where the table reaches it.
public struct BreakDue: TransitionGuard {
    public init() {}
    public func holds(_ f: inout BrainFacts, at t: TimeInterval) -> Bool {
        f.breaks.update(at: t, lastKeyAt: f.lastKeyAt, limit: f.config.breakReminder)
    }
}

/// A key came in within the typing window.
public struct KeyedRecently: TransitionGuard {
    public init() {}
    public func holds(_ f: inout BrainFacts, at t: TimeInterval) -> Bool { t - f.lastKeyAt < CatBrain.typingWindow }
}

/// No input for the drowsy delay: half the sleep delay, at most a minute (halved at bedtime).
public struct IdleBeyondDrowsyDelay: TransitionGuard {
    public init() {}
    public func holds(_ f: inout BrainFacts, at t: TimeInterval) -> Bool {
        t - f.lastInputAt >= min(60, f.config.sleepDelay / 2) * (f.bedtime ? 0.5 : 1)
    }
}

public struct Always: TransitionGuard {
    public init() {}
    public func holds(_ f: inout BrainFacts, at t: TimeInterval) -> Bool { true }
}
