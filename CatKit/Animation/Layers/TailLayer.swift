import CoreGraphics
import Foundation

public struct TailSway: Trait, Equatable {
    public let amount: CGFloat
    public init(_ amount: CGFloat) { self.amount = amount }
    public static var standard: TailSway { TailSway(0.11) }
}

/// Tail physics: a slow sway, a lash while in the zone, and a flick on every paw landing.
struct TailLayer: AnimationLayer {
    private var tail: TailChain
    private var tailFlick = Spring(value: 0, halfLife: 0.12)
    private var tailSway = TailSway.standard

    init(layout: CatLayout) {
        let base = Pose(layout: layout)
        tail = TailChain(segments: layout.tailSegments, length: layout.tailSegmentLength)
        for _ in 0..<120 { tail.step(baseAngle: base.tailBase, curl: base.tailCurl, dt: 1.0 / 60) }
    }

    mutating func enter(_ mode: ResolvedMode, from previous: ResolvedMode, _ ctx: inout AnimationContext) {
        tailSway = mode[TailSway.self]
    }

    mutating func pawLanded(_ landing: PawLanding, _ ctx: inout AnimationContext) {
        tailFlick.kick(ctx.reduceMotion ? 0.8 : 2.2)
    }

    mutating func apply(_ frame: inout AnimationFrame, _ ctx: inout AnimationContext) {
        let t = ctx.now
        let motion = ctx.motion
        tailFlick.step(ctx.dt)
        let sway = tailSway.amount * motion * sin(CGFloat(t) / 1.3 * 2)
        let lash = ctx.inZone ? 0.22 * motion * sin(2 * .pi * CGFloat(t) / 0.9) : 0
        tail.step(baseAngle: frame.pose.tailBase + sway + lash + tailFlick.value, curl: frame.pose.tailCurl, dt: ctx.dt)
        frame.pose.tailAngles = tail.angles
    }
}
