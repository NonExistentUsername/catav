import CoreGraphics
import Foundation

/// The bucket's own motion: during a refill it drops behind the keyboard and pops back up full;
/// during a bite a kernel rides in the left paw from the bucket to the mouth.
struct PopcornMotionLayer: AnimationLayer {
    /// When, as fractions of the bite, the kernel is in the paw (taken from the heap … eaten).
    static let heldWindow: ClosedRange<Double> = 0.3...0.6
    /// How far the refill drops the bucket (out of sight behind the keyboard).
    static let refillDrop: CGFloat = 42
    /// The kernel sits on top of the paw.
    static let heldOffset = CGVector(dx: -0.5, dy: -4)

    private var eatStart: TimeInterval = -.infinity
    private var refillStart: TimeInterval = -.infinity

    mutating func enter(_ mode: ResolvedMode, from previous: ResolvedMode, _ ctx: inout AnimationContext) {
        eatStart = -.infinity   // an interrupted bite drops its kernel (a refill still finishes)
    }

    mutating func receive(_ output: BrainOutput, _ ctx: inout AnimationContext) {
        if output.startedActivity == .eatPopcorn { eatStart = ctx.now }
        if output.startedActivity == .refillPopcorn { refillStart = ctx.now }
    }

    mutating func apply(_ frame: inout AnimationFrame, _ ctx: inout AnimationContext) {
        guard let i = frame.pose.props.firstIndex(where: { $0.id == .popcornBucket }) else { return }
        var p = frame.pose.props[i]
        let r = (ctx.now - refillStart) / Activity.refillPopcorn.duration
        if r >= 0, r < 1 {
            p.drop = max(p.drop, Self.refillDrop * Self.refillCurve(CGFloat(r), bounce: !ctx.reduceMotion))
            if r < 0.45 { p.fill = 0 }   // it goes down empty and comes back full
        }
        let e = (ctx.now - eatStart) / Activity.eatPopcorn.duration
        if e >= 0, e < 1 {
            if e < Self.heldWindow.lowerBound { p.fill = min(1, p.fill + 1 / Double(Popcorn.capacity)) }
            if Self.heldWindow.contains(e) {
                let paw = frame.pose.pawL.target
                p.held = CGPoint(x: paw.x + Self.heldOffset.dx, y: paw.y + Self.heldOffset.dy)
            }
        }
        frame.pose.props[i] = p
    }

    /// 0 → 1 → 0 over the refill: down fast, a short pause out of sight, back up with a small bounce.
    static func refillCurve(_ r: CGFloat, bounce: Bool) -> CGFloat {
        switch r {
        case ..<0.3: let u = r / 0.3; return u * u
        case ..<0.5: return 1
        default:
            let u = (r - 0.5) / 0.5
            return 1 - (bounce ? PropsLayer.overshoot(u) : PropsLayer.easeOut(u))
        }
    }
}
