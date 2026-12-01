import CoreGraphics
import Foundation

/// A dozing cat's head bobs slowly as it types: a 3 s sway, and every fourth one a deeper dip that
/// it catches with a small jerk back up. Fades in over 1 s on nodding off.
struct DozeBobLayer: AnimationLayer {
    private var dozingSince: TimeInterval?

    mutating func enter(_ mode: ResolvedMode, from previous: ResolvedMode, _ ctx: inout AnimationContext) {
        dozingSince = mode.path.contains(.dozingAtKeys) ? ctx.now : nil
    }

    mutating func apply(_ frame: inout AnimationFrame, _ ctx: inout AnimationContext) {
        guard let since = dozingSince else { return }
        let t = ctx.now - since
        let fade = CGFloat(min(1, t))
        let cycle = t / 3, phase = cycle - floor(cycle)
        var dy = 1.2 * sin(2 * .pi * phase)
        if Int(cycle) % 4 == 3 {   // the deep dip: sinks, then catches itself
            dy += phase < 0.8 ? 2.5 * sin(.pi * phase / 0.8) : -1.2 * sin(.pi * (phase - 0.8) / 0.2)
        }
        frame.pose.headOffset.dy += CGFloat(dy) * fade * ctx.motion
        frame.pose.headTilt += CGFloat(0.02 * sin(2 * .pi * phase + 1)) * fade * ctx.motion
    }
}
