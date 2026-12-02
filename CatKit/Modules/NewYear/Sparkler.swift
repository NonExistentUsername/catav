import CoreGraphics
import QuartzCore

public extension Activity {
    /// At midnight the cat holds up a sparkler for 10 s, waving it in small circles, eyes bright.
    /// Only the New Year's Eve mood starts it.
    static let holdSparkler = Activity(name: "holdSparkler", weight: 0, sleepyWeight: 0, clip: ClipSpec("holdSparkler") { a in
        let up: [PoseChannel: CGFloat] = [.pawRWeight: 1, .eyeOpen: 0.12, .eyeSmile: 0.3, .earL: -0.12, .earR: -0.12,
                                          .gazeX: 0.35, .gazeY: -0.35, .headTilt: 0.04]
        var keys = [ClipKey(0), ClipKey(0.6, up, pawR: a.pawR(124, 86))]
        let circle: [CGPoint] = [CGPoint(x: 127, y: 83), CGPoint(x: 122, y: 84.5), CGPoint(x: 125.5, y: 88), CGPoint(x: 121.5, y: 87)]
        var t = 1.4
        var i = 0
        while t < 9.2 {
            keys.append(ClipKey(t, up, pawR: a.pawR(circle[i % 4].x, circle[i % 4].y)))
            t += 0.8
            i += 1
        }
        keys.append(ClipKey(9.4, up, pawR: a.pawR(124, 86)))
        keys.append(ClipKey(10))
        return Clip(duration: 10, keys: keys)
    })
}

public extension PropID {
    static let sparkler = PropID("sparkler")
}

/// The sparkler, in the right paw while the cat holds it: until its 10 s are up, or the moment the
/// activity is cut (typing, Nap Now, being picked up all end the current activity).
public struct Sparkler: Prop {
    public init() {}
    public var id: PropID { .sparkler }
    public func state(_ facts: BrainFacts, at t: TimeInterval) -> Double? {
        facts[NewYearFact.self].sparklerUntil > t && facts.activity.activityUntil > t ? 1 : nil
    }
    @MainActor public func makeDrawing(_ scene: PropScene) -> any PropDrawing { SparklerDrawing(layout: scene.layout) }
}

/// The approved sparkler: a bare wire handle, the rough coating, a white-hot burning point with a
/// warm glow, forked sparks that flicker (new ones every 1/16 s), and the spent grey wire above.
@MainActor
final class SparklerDrawing: PropDrawing {
    let parts: [PropPart]
    private let group: CALayer
    private let inner: CAShapeLayer, outer: CAShapeLayer, forks: CAShapeLayer, stars: CAShapeLayer
    private let burn: CGPoint
    private var frame = -1

    init(layout: CatLayout) {
        let c = layout.canvas
        let paw = layout.restPawR
        group = LayerKit.group(c)
        let a = CGPoint(x: paw.x + 1.2, y: paw.y - 2.6), z = CGPoint(x: paw.x + 23, y: paw.y - 33)
        func at(_ t: CGFloat) -> CGPoint { CGPoint(x: a.x + (z.x - a.x) * t, y: a.y + (z.y - a.y) * t) }
        let g = group
        func line(_ t0: CGFloat, _ t1: CGFloat, _ hex: UInt32, _ w: CGFloat, _ alpha: CGFloat = 1) {
            let l = LayerKit.shape(c, stroke: RGBA(hex, alpha).cgColor, width: w)
            let p = CGMutablePath(); p.move(to: at(t0)); p.addLine(to: at(t1))
            l.path = p; l.fillColor = nil; l.lineCap = .round
            g.addSublayer(l)
        }
        let b: CGFloat = 0.72
        burn = at(b)
        line(0, 0.42, 0x9BA1A8, 0.75)
        line(0.42, b, 0x5C4F46, 1.75)
        line(0.44, b - 0.02, 0x7A6B60, 0.5, 0.6)
        line(b, b + 0.07, 0xD9521E, 0.7)
        line(b + 0.07, 1, 0x8D8D8D, 0.55)
        let glow1 = LayerKit.shape(c, fill: RGBA(0xFFB347, 0.12).cgColor); glow1.path = LayerKit.ellipse(burn, 10, 10)
        let glow2 = LayerKit.shape(c, fill: RGBA(0xFFC870, 0.26).cgColor); glow2.path = LayerKit.ellipse(burn, 5.2, 5.2)
        g.addSublayer(glow1); g.addSublayer(glow2)
        func sparks(_ hex: UInt32, _ w: CGFloat) -> CAShapeLayer {
            let l = LayerKit.shape(c, stroke: RGBA(hex).cgColor, width: w)
            l.fillColor = nil; l.lineCap = .round
            g.addSublayer(l)
            return l
        }
        outer = sparks(0xFF9A3C, 0.4)
        forks = sparks(0xFFB04A, 0.3)
        inner = sparks(0xFFF3C4, 0.5)
        stars = sparks(0xFFE7A0, 0.3)
        let core = LayerKit.shape(c, fill: RGBA(0xFFFDF2).cgColor, stroke: RGBA(0xFFE38A, 0.9).cgColor, width: 0.5)
        core.path = LayerKit.ellipse(burn, 1.7, 1.7)
        g.addSublayer(core)
        parts = [PropPart(anchor: .rightPaw, layer: group)]
    }

    func apply(_ pose: PropPose) {
        let f = Int(pose.clock * 16)
        if f != frame { frame = f; flicker(seed: UInt64(bitPattern: Int64(f))) }
        group.transform = LayerKit.scale(pose.shown, pose.shown, about: burn)
        group.opacity = Float(1 - pose.leaving)
    }

    /// Twenty forked sparks in fresh directions and lengths.
    private func flicker(seed: UInt64) {
        var rng = SplitMix64(seed: seed &+ 2032)
        let b = burn
        let i = CGMutablePath(), o = CGMutablePath(), fk = CGMutablePath(), st = CGMutablePath()
        for n in 0..<20 {
            let ang = CGFloat(n) / 20 * 2 * .pi + CGFloat(Double.random(in: -0.15...0.15, using: &rng))
            let len = CGFloat(Double.random(in: 4.5...10.5, using: &rng))
            let kink = CGFloat(Double.random(in: -0.5...0.5, using: &rng))
            let dir = CGVector(dx: cos(ang), dy: sin(ang)), perp = CGVector(dx: -sin(ang), dy: cos(ang))
            func p(_ f: CGFloat, _ k: CGFloat = 0) -> CGPoint {
                CGPoint(x: b.x + dir.dx * len * f + perp.dx * k, y: b.y + dir.dy * len * f + perp.dy * k)
            }
            i.move(to: p(0.12)); i.addLine(to: p(0.5, kink))
            o.move(to: p(0.5, kink)); o.addLine(to: p(1, kink * 0.3))
            let fa = ang + (n % 2 == 0 ? 0.6 : -0.6), fl = len * 0.3
            let f0 = p(0.66, kink * 0.8)
            fk.move(to: f0); fk.addLine(to: CGPoint(x: f0.x + cos(fa) * fl, y: f0.y + sin(fa) * fl))
            if n % 3 == 0 {
                let e = p(1.08), r: CGFloat = 0.8
                st.move(to: CGPoint(x: e.x - r, y: e.y)); st.addLine(to: CGPoint(x: e.x + r, y: e.y))
                st.move(to: CGPoint(x: e.x, y: e.y - r)); st.addLine(to: CGPoint(x: e.x, y: e.y + r))
            }
        }
        inner.path = i; outer.path = o; forks.path = fk; stars.path = st
    }
}
