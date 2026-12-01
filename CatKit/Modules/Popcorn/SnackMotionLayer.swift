import CoreGraphics
import Foundation

/// A snack cup's own motion, shared by the popcorn bucket and the tea mug: during a refill it drops
/// behind the keyboard and pops back up full; during a bite or sip the paw holds a piece (or the mug).
struct SnackMotionLayer: AnimationLayer {
    /// How far the refill drops the cup (out of sight behind the keyboard).
    static let refillDrop: CGFloat = 42
    /// How far into the refill (0…1) the cup is out of sight; matches the clip's "bottom" marker.
    private static let bottom = 0.45

    private let prop: PropID
    private let bite: ClipID
    private let refill: ClipID
    /// The marker at which the cup loses a piece (popcorn: the paw takes it; tea: the sip).
    private let consumedAt: String
    /// The marker at which the paw lets go (popcorn: eaten; tea: the mug is back down).
    private let releasedAt: String

    private var refillStart: TimeInterval = -.infinity
    /// A bite or sip is under way and the cup still shows the piece it will lose.
    private var pieceInCup = false
    /// The paw holds something (from the clip's "grab" to its release marker).
    private var holding = false
    /// The refill's cup is still out of sight with the empty heap (until its "bottom").
    private var emptyCup = false

    init(prop: PropID, bite: ClipID, refill: ClipID, consumedAt: String, releasedAt: String) {
        self.prop = prop
        self.bite = bite
        self.refill = refill
        self.consumedAt = consumedAt
        self.releasedAt = releasedAt
    }

    static let popcorn = LayerSpec(name: "popcornMotion") { _, _ in
        SnackMotionLayer(prop: .popcornBucket, bite: Activity.eatPopcorn.clip, refill: Activity.refillPopcorn.clip,
                         consumedAt: "grab", releasedAt: "eat")
    }
    static let tea = LayerSpec(name: "teaMotion") { _, _ in
        SnackMotionLayer(prop: .teaMug, bite: Activity.sipTea.clip, refill: Activity.refillTea.clip,
                         consumedAt: "eat", releasedAt: "down")
    }

    mutating func clipEvent(_ event: ClipEvent, _ ctx: inout AnimationContext) {
        switch event {
        case .started(let id) where id == bite: pieceInCup = true
        case .marker(let id, let name) where id == bite:
            if name == "grab" { holding = true }
            if name == consumedAt { pieceInCup = false }
            if name == releasedAt { holding = false }
        case .ended(let id, _) where id == bite: pieceInCup = false; holding = false
        case .started(let id) where id == refill: refillStart = ctx.now; emptyCup = true
        case .marker(let id, "bottom") where id == refill: emptyCup = false   // a cut refill keeps dropping: see apply
        default: break
        }
    }

    mutating func apply(_ frame: inout AnimationFrame, _ ctx: inout AnimationContext) {
        guard let i = frame.pose.props.firstIndex(where: { $0.id == prop }) else { return }
        var p = frame.pose.props[i]
        let r = (ctx.now - refillStart) / 1.0
        if r >= 0, r < 1 { p.drop += Self.refillDrop * Self.refillCurve(CGFloat(r), bounce: !ctx.reduceMotion) }
        if r >= Self.bottom { emptyCup = false }   // the cup's own curve reaches the bottom even if the clip was cut
        if emptyCup { p.fill = 0 }   // it goes down empty and comes back full
        if pieceInCup { p.fill = min(1, p.fill + 1 / Double(Popcorn.capacity)) }
        p.holding = holding && p.leaving == 0   // a cup that's going away is set down first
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
