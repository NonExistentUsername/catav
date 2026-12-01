import CoreGraphics
import Foundation

/// When the snow on the ears resets (its fill drops) and the cat is resting, it shakes its head and
/// flicks its ears for a moment. In any other mood the snow just slides off: no motion.
struct SnowShakeLayer: AnimationLayer {
    static let duration: TimeInterval = 0.6

    private var resting = false
    private var lastFill: Double?
    private var shakeStart: TimeInterval = -.infinity

    mutating func enter(_ mode: ResolvedMode, from previous: ResolvedMode, _ ctx: inout AnimationContext) {
        resting = mode.path.contains(.resting)
    }

    mutating func apply(_ frame: inout AnimationFrame, _ ctx: inout AnimationContext) {
        guard let snow = frame.pose.props.first(where: { $0.id == .settledSnow }) else { lastFill = nil; return }
        if let last = lastFill, last - snow.fill > 0.5, resting { shakeStart = ctx.now }
        lastFill = snow.fill
        let u = (ctx.now - shakeStart) / Self.duration
        guard u >= 0, u < 1 else { return }
        // Two and a half swings: a whole number of swings would vanish when sampled at 10 fps (sleepy rates).
        let wave = CGFloat(sin(u * 5 * .pi) * (1 - u)) * ctx.motion
        frame.pose.headTilt += 0.14 * wave
        frame.pose.earL += 0.3 * wave
        frame.pose.earR -= 0.3 * wave
    }
}
