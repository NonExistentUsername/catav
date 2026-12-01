import CoreGraphics
import Foundation

/// The fast whisker tremble that carries a purr.
public struct PurrTremble: Trait, Equatable {
    public let on: Bool
    public init(_ on: Bool) { self.on = on }
    public static var standard: PurrTremble { PurrTremble(false) }
}

/// Purr is carried by sound and a whisker tremble, never by shaking the whole body
/// (a 24 Hz jitter beats against the display refresh).
struct PurrLayer: AnimationLayer {
    private var purrTremble = PurrTremble.standard

    mutating func enter(_ mode: ResolvedMode, from previous: ResolvedMode, _ ctx: inout AnimationContext) {
        purrTremble = mode[PurrTremble.self]
    }

    mutating func apply(_ frame: inout AnimationFrame, _ ctx: inout AnimationContext) {
        if purrTremble.on { frame.pose.whiskers += (ctx.reduceMotion ? 0.15 : 0.35) * sin(2 * .pi * 18 * CGFloat(ctx.now)) }
    }
}
