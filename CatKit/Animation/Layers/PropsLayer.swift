import CoreGraphics
import Foundation

/// How a prop looks this frame.
public struct PropPose: Sendable, Equatable {
    public var id: PropID
    public var fill: Double
    /// 0 … 1, with a little overshoot as it pops in.
    public var shown: CGFloat
    /// Canvas units downward (slides behind the keyboard).
    public var drop: CGFloat
    /// The cat holds a piece of it in a paw (drawn by the prop's paw parts).
    public var holding: Bool
    /// 0 … 1 while the prop goes away (each drawing leaves its own way: the bucket sinks behind the
    /// keyboard, headphones lift and fade).
    public var leaving: CGFloat
    /// The animation time, for props that move by themselves (steam, lights, snow).
    public var clock: TimeInterval
    /// Which look the drawing shows (`Prop.variant`).
    public var variant: Int

    public init(id: PropID, fill: Double, shown: CGFloat, drop: CGFloat, holding: Bool = false, leaving: CGFloat = 0,
                clock: TimeInterval = 0, variant: Int = 0) {
        self.id = id
        self.fill = fill
        self.shown = shown
        self.drop = drop
        self.holding = holding
        self.leaving = leaving
        self.clock = clock
        self.variant = variant
    }
}

/// Props pop in when the brain says they're there and slide away when it stops saying so.
/// Generic: feature-specific prop motion belongs to the feature's own layer, after this one.
struct PropsLayer: AnimationLayer {
    static let popIn: TimeInterval = 0.25
    static let slideAway: TimeInterval = 0.35
    /// Far enough to sink a prop of the popcorn bucket's height behind the keyboard's top edge.
    static let slideDistance: CGFloat = 42

    private var wanted: [PropState] = []
    private var appeared: [PropID: (since: TimeInterval, fill: Double, variant: Int)] = [:]
    private var leaving: [PropID: (since: TimeInterval, fill: Double, variant: Int)] = [:]

    mutating func receive(_ output: BrainOutput, _ ctx: inout AnimationContext) { wanted = output.props }

    mutating func apply(_ frame: inout AnimationFrame, _ ctx: inout AnimationContext) {
        guard !wanted.isEmpty || !appeared.isEmpty || !leaving.isEmpty else { return }
        let t = ctx.now
        var poses: [PropPose] = []
        for p in wanted {
            leaving[p.id] = nil
            let since = appeared[p.id]?.since ?? t
            appeared[p.id] = (since, p.fill, p.variant)
            let u = CGFloat((t - since) / Self.popIn)
            poses.append(PropPose(id: p.id, fill: p.fill, shown: ctx.reduceMotion ? Self.easeOut(u) : Self.overshoot(u),
                                  drop: 0, clock: t, variant: p.variant))
        }
        for (id, a) in appeared where !wanted.contains(where: { $0.id == id }) {
            appeared[id] = nil
            leaving[id] = (t, a.fill, a.variant)
        }
        for (id, l) in leaving {
            let u = CGFloat((t - l.since) / Self.slideAway)
            if u >= 1 { leaving[id] = nil; continue }
            poses.append(PropPose(id: id, fill: l.fill, shown: 1, drop: 0, leaving: u, clock: t, variant: l.variant))
        }
        frame.pose.props = poses
    }

    /// Ease-out to 1, no overshoot (Reduce Motion).
    static func easeOut(_ u: CGFloat) -> CGFloat {
        let x = min(1, max(0, u))
        return 1 - (1 - x) * (1 - x)
    }

    /// Ease-out with a small overshoot, settling at 1.
    static func overshoot(_ u: CGFloat) -> CGFloat {
        guard u < 1 else { return 1 }
        let x = max(0, u) - 1
        return 1 + 2.2 * x * x * x + 1.2 * x * x
    }
}
