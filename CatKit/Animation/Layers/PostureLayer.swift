import CoreGraphics
import Foundation

/// While typing, the body does the reaching: it leans toward the keys and lifts for lower rows,
/// and the head follows the body.
struct PostureLayer: AnimationLayer {
    private var lean = Spring(value: 0, halfLife: 0.14)
    private var emaX: CGFloat = 100
    private var leanTarget: CGFloat = 0
    private var reach = Spring(value: 0, halfLife: 0.1)
    private var reachTarget: CGFloat = 0
    private var lastTypingAt: TimeInterval = -.infinity

    mutating func receive(_ output: BrainOutput, _ ctx: inout AnimationContext) {
        for case let .press(paw, target, _, _, _) in output.pawCommands {
            let goal = ctx.layout.canvasPoint(keyboardPoint: target, geometry: ctx.geometry)
            lastTypingAt = ctx.now
            // The body does the reaching: lean toward where typing is happening, and further
            // when a key is beyond comfortable reach; lean forward for lower rows.
            emaX += 0.3 * (goal.x - emaX)
            let unleaned = ctx.layout.shoulder(paw)
            let l0 = unleaned.distance(to: goal)
            let extra = (goal.x < unleaned.x ? -1 : 1) * clamp(l0 - 38, 0, 16)
            leanTarget = clamp(clamp(0.22 * (emaX - 100), -8, 8) + extra, -22, 22)
            reachTarget = clamp((goal.y - 112) * 0.3, 0, 9)
        }
    }

    mutating func apply(_ frame: inout AnimationFrame, _ ctx: inout AnimationContext) {
        let t = ctx.now
        lean.target = t - lastTypingAt < 0.6 ? leanTarget : 0
        lean.step(ctx.dt)
        frame.pose.bodyLean += lean.value
        reach.target = t - lastTypingAt < 0.6 ? reachTarget : 0
        reach.step(ctx.dt)
        frame.pose.bodyLift += reach.value

        // The head follows the leaning body (which rotates rather than slides).
        frame.pose.headOffset.dx += frame.pose.bodyLean * 0.55
        frame.pose.headTilt += ctx.layout.leanAngle(frame.pose.bodyLean) * 0.6
        frame.pose.headOffset.dy += frame.pose.bodyLift + frame.pose.bodySquash * 6 - frame.pose.breath * 0.6
    }
}
