import CoreGraphics
import Foundation

/// When the snow on the ears resets (its fill drops) and the cat is resting with no other clip
/// playing, it shakes its head and flicks its ears for a moment while the caps shrink away. In any
/// other mood, or over another clip, the snow just slides off: no motion. A shake stops at once if
/// the cat leaves resting (the person starts typing).
struct SnowShakeLayer: AnimationLayer {
    static let duration: TimeInterval = 0.6

    private var resting = false
    private var playing: Set<ClipID> = []
    private var lastFill: Double?
    /// When the running shake began, and how full the caps were.
    private var shake: (start: TimeInterval, fill: Double)?

    mutating func enter(_ mode: ResolvedMode, from previous: ResolvedMode, _ ctx: inout AnimationContext) {
        resting = mode.path.contains(.resting)
        if !resting { shake = nil }
    }

    mutating func clipEvent(_ event: ClipEvent, _ ctx: inout AnimationContext) {
        switch event {
        case .started(let id): playing.insert(id)
        case .ended(let id, _): playing.remove(id)
        case .marker: break
        }
    }

    mutating func apply(_ frame: inout AnimationFrame, _ ctx: inout AnimationContext) {
        guard let i = frame.pose.props.firstIndex(where: { $0.id == .settledSnow }) else {
            lastFill = nil
            shake = nil
            return
        }
        let fill = frame.pose.props[i].fill
        if let last = lastFill, last - fill > 0.5, resting, playing.isEmpty { shake = (ctx.now, last) }
        lastFill = fill
        guard let s = shake else { return }
        let u = (ctx.now - s.start) / Self.duration
        guard u >= 0, u < 1 else { shake = nil; return }
        // The caps shrink away as the head shakes them off (gone by 80 % of the shake).
        let g = min(1, u / 0.8), gone = g * g * (3 - 2 * g)
        frame.pose.props[i].fill = max(fill, s.fill * (1 - gone))
        // Two and a half swings: a whole number would vanish when sampled at 10 fps (sleepy rates).
        let wave = CGFloat(sin(u * 5 * .pi) * (1 - u)) * ctx.motion
        frame.pose.headTilt += 0.14 * wave
        frame.pose.earL += 0.3 * wave
        frame.pose.earR -= 0.3 * wave
    }
}
