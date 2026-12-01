import Foundation

// The conditions of the core transitions; the feature modules keep their own.

/// The person is carrying the cat (⌥-drag).
public struct IsDragged: Condition {
    public init() {}
    public func holds(_ f: BrainFacts, at t: TimeInterval) -> Bool { f.dragged }
}

/// Secure Input is on (a password field has focus) and the keyboard is in use.
public struct SecureInputWatched: Condition {
    public init() {}
    public func holds(_ f: BrainFacts, at t: TimeInterval) -> Bool {
        f.secureOn && t - f.lastKeyboardAt < CatBrain.coverWindow
    }
}

/// A key came in within the typing window.
public struct KeyedRecently: Condition {
    public init() {}
    public func holds(_ f: BrainFacts, at t: TimeInterval) -> Bool { t - f.lastKeyAt < CatBrain.typingWindow }
}

public struct Always: Condition {
    public init() {}
    public func holds(_ f: BrainFacts, at t: TimeInterval) -> Bool { true }
}
