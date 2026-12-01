import CoreGraphics
import Foundation

/// The bucket's own motion: during a refill it drops behind the keyboard and pops back up full;
/// during a bite a kernel rides in the left paw from the bucket to the mouth.
struct PopcornMotionLayer: AnimationLayer {
    /// How far the refill drops the bucket (out of sight behind the keyboard).
    static let refillDrop: CGFloat = 42
    /// The kernel sits on top of the paw.
    static let heldOffset = CGVector(dx: -0.5, dy: -4)

    /// How far into the refill (0…1) the bucket is out of sight; matches the clip's "bottom" marker.
    private static let bottom = 0.45
    private var refillStart: TimeInterval = -.infinity
    /// A bite is under way and the paw has not yet taken its piece from the heap.
    private var pieceOnHeap = false
    /// The kernel is in the paw (from the clip's "grab" to its "eat").
    private var holding = false
    /// The refill's bucket is still out of sight with the empty heap (until its "bottom").
    private var emptyHeap = false

    mutating func clipEvent(_ event: ClipEvent, _ ctx: inout AnimationContext) {
        switch event {
        case .started(Activity.eatPopcorn.clip): pieceOnHeap = true
        case .marker(Activity.eatPopcorn.clip, "grab"): pieceOnHeap = false; holding = true
        case .marker(Activity.eatPopcorn.clip, "eat"): holding = false
        case .ended(Activity.eatPopcorn.clip, _): pieceOnHeap = false; holding = false
        case .started(Activity.refillPopcorn.clip): refillStart = ctx.now; emptyHeap = true
        case .marker(Activity.refillPopcorn.clip, "bottom"): emptyHeap = false   // a cut refill keeps the bucket dropping: see apply
        default: break
        }
    }

    mutating func apply(_ frame: inout AnimationFrame, _ ctx: inout AnimationContext) {
        guard let i = frame.pose.props.firstIndex(where: { $0.id == .popcornBucket }) else { return }
        var p = frame.pose.props[i]
        let r = (ctx.now - refillStart) / Activity.refillPopcorn.duration
        if r >= 0, r < 1 { p.drop += Self.refillDrop * Self.refillCurve(CGFloat(r), bounce: !ctx.reduceMotion) }
        if r >= Self.bottom { emptyHeap = false }   // the bucket's own curve reaches the bottom even if the clip was cut
        if emptyHeap { p.fill = 0 }   // it goes down empty and comes back full
        if pieceOnHeap { p.fill = min(1, p.fill + 1 / Double(Popcorn.capacity)) }
        if holding {
            let paw = frame.pose.pawL.target
            p.held = CGPoint(x: paw.x + Self.heldOffset.dx, y: paw.y + Self.heldOffset.dy)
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
