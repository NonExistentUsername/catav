import CoreGraphics
import Foundation

// The animator's per-mode settings, read when a mode begins.

/// How fast the pose springs follow their targets.
public struct Smoothing: Trait, Equatable {
    public var eyeHalfLife: CGFloat
    public var bodyHalfLife: CGFloat
    public init(eyeHalfLife: CGFloat = 0.07, bodyHalfLife: CGFloat = 0.14) {
        self.eyeHalfLife = eyeHalfLife
        self.bodyHalfLife = bodyHalfLife
    }
    public static var standard: Smoothing { Smoothing() }
}

/// Ears perk and eyes widen while ⌥ is held over the cat.
public struct AnticipatesGrab: Trait, Equatable {
    public let on: Bool
    public init(_ on: Bool) { self.on = on }
    public static var standard: AnticipatesGrab { AnticipatesGrab(true) }
}

/// The breathing cycle; `sighs` adds an occasional deeper breath.
public struct Breathing: Trait, Equatable {
    public var scale: CGFloat
    public var period: CGFloat
    public var sighs: Bool
    public init(scale: CGFloat = 1, period: CGFloat = 3.0, sighs: Bool = false) {
        self.scale = scale
        self.period = period
        self.sighs = sighs
    }
    public static var standard: Breathing { Breathing() }
}

/// An occasional ear flick.
public struct EarFlicks: Trait, Equatable {
    public let on: Bool
    public init(_ on: Bool) { self.on = on }
    public static var standard: EarFlicks { EarFlicks(false) }
}

public struct Blinking: Trait, Equatable {
    public let on: Bool
    public init(_ on: Bool) { self.on = on }
    public static var standard: Blinking { Blinking(true) }
}

/// The fast whisker tremble that carries a purr.
public struct PurrTremble: Trait, Equatable {
    public let on: Bool
    public init(_ on: Bool) { self.on = on }
    public static var standard: PurrTremble { PurrTremble(false) }
}

public struct TailSway: Trait, Equatable {
    public let amount: CGFloat
    public init(_ amount: CGFloat) { self.amount = amount }
    public static var standard: TailSway { TailSway(0.11) }
}

/// Sleep letters appear this long after the mode begins; `nil` = never.
public struct Zzz: Trait, Equatable {
    public let after: TimeInterval?
    public init(after: TimeInterval?) { self.after = after }
    public static var standard: Zzz { Zzz(after: nil) }
}

/// Kneading starts this long after the mode begins; `nil` = never.
public struct Kneading: Trait, Equatable {
    public let after: TimeInterval?
    public init(after: TimeInterval?) { self.after = after }
    public static var standard: Kneading { Kneading(after: nil) }
}

/// How fast a paw that isn't typing follows its resting position.
public struct FreePaws: Trait, Equatable {
    public let halfLife: CGFloat
    public init(halfLife: CGFloat) { self.halfLife = halfLife }
    public static var standard: FreePaws { FreePaws(halfLife: 0.1) }
}
