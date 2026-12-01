import CoreGraphics
import Foundation

/// Something the cat senses, sent to `CatBrain.receive(_:at:)`. A small value type that never
/// carries typed text: key codes, flags and enums only. A new sense adds its own stimulus type.
public protocol Stimulus: Sendable {}

/// A key went down, up or changed a modifier. Carries no characters (only the view sees those,
/// for its key pop-up); `typesText` says whether the press typed visible text.
public struct KeyInput: Stimulus, Equatable {
    public var kind: KeyEvent.Kind
    public var code: KeyCode
    public var isRepeat: Bool
    public var modifiers: ModifierSet
    /// True for a press that types visible text (letters, digits, punctuation, space).
    public var typesText: Bool

    public init(kind: KeyEvent.Kind, code: KeyCode, isRepeat: Bool = false, modifiers: ModifierSet = [],
                typesText: Bool = false) {
        self.kind = kind
        self.code = code
        self.isRepeat = isRepeat
        self.modifiers = modifiers
        self.typesText = typesText
    }

    /// `e` without its characters.
    public init(_ e: KeyEvent) {
        self.init(kind: e.kind, code: e.code, isRepeat: e.isRepeat, modifiers: e.modifiers, typesText: e.producesCharacter)
    }

    public var isDelete: Bool {
        kind == .down && (code == .delete || code == .forwardDelete)
    }
}

/// The pointer is at `point` (canvas units), or left the cat's window (`nil`).
public struct PointerMoved: Stimulus, Equatable {
    public var point: CGPoint?
    public var overCat: Bool
    public init(point: CGPoint?, overCat: Bool) { self.point = point; self.overCat = overCat }
}

/// The cat started an activity (forced or spontaneous). Sent through `receive` in the tick it starts,
/// so projections can react to the cat's own actions.
public struct ActivityStarted: Stimulus, Equatable {
    public let activity: Activity
    public init(activity: Activity) { self.activity = activity }
}

/// The system's idle times: seconds since any input and since the last keyboard event.
public struct ActivityReport: Stimulus, Equatable {
    public var sinceAnyInput: TimeInterval
    public var sinceKeyboard: TimeInterval
    public init(sinceAnyInput: TimeInterval, sinceKeyboard: TimeInterval) {
        self.sinceAnyInput = sinceAnyInput
        self.sinceKeyboard = sinceKeyboard
    }
}

/// Secure Input (a password field) turned on or off. Sent only on a change; the brain starts with it off.
public struct SecureInputChanged: Stimulus, Equatable {
    public var on: Bool
    public init(on: Bool) { self.on = on }
}

/// Bedtime started or ended. Sent only on a change; the brain starts outside bedtime.
public struct BedtimeChanged: Stimulus, Equatable {
    public var on: Bool
    public init(on: Bool) { self.on = on }
}

/// "Nap Now": sleep until a key press or a stroke.
public struct NapRequested: Stimulus, Equatable {
    public init() {}
}

/// The modifiers the system says are down; held modifiers not in the set are released (lost key-ups).
public struct ModifiersReported: Stimulus, Equatable {
    public var modifiers: ModifierSet
    public init(modifiers: ModifierSet) { self.modifiers = modifiers }
}

/// Drop queued paw commands and release every hold (the view paused or hid).
public struct TransientInputReset: Stimulus, Equatable {
    public init() {}
}

/// The person picked the cat up.
public struct DragBegan: Stimulus, Equatable {
    public init() {}
}

/// The person put the cat down.
public struct DragEnded: Stimulus, Equatable {
    public init() {}
}

/// Play `activity` now (menu, settings preview).
public struct ActivityRequested: Stimulus, Equatable {
    public var activity: Activity
    public init(activity: Activity) { self.activity = activity }
}
