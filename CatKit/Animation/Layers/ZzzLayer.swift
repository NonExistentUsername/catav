import Foundation

/// Sleep letters appear this long after the mode begins; `nil` = never.
public struct Zzz: Trait, Equatable {
    public let after: TimeInterval?
    public init(after: TimeInterval?) { self.after = after }
    public static var standard: Zzz { Zzz(after: nil) }
}

/// Shows the sleep letters once the mode has lasted its `Zzz` delay.
struct ZzzLayer: AnimationLayer {
    private var zzz = Zzz.standard

    mutating func enter(_ mode: ResolvedMode, from previous: ResolvedMode, _ ctx: inout AnimationContext) {
        zzz = mode[Zzz.self]
    }

    mutating func apply(_ frame: inout AnimationFrame, _ ctx: inout AnimationContext) {
        frame.pose.zzz = zzz.after.map { ctx.now - ctx.modeSince > $0 } ?? false
    }
}
