import QuartzCore

public extension PropID {
    static let garland = PropID("garland")
}

/// A string of lights around the keyboard while New Year's decorations are up and Garlands is on.
/// Its variant is `colors × 10 + lightMode`.
public struct Garland: Prop {
    public init() {}
    public var id: PropID { .garland }
    public func state(_ facts: BrainFacts, at t: TimeInterval) -> Double? {
        NewYearModule.decorated(facts) && facts.config.modules[NewYearModule.garlands] ? 1 : nil
    }
    public func variant(_ facts: BrainFacts, at t: TimeInterval) -> Int {
        let m = facts.config.modules
        return Int(m[NewYearModule.colors]) * 10 + Int(m[NewYearModule.lightMode])
    }
    @MainActor public func makeDrawing(_ scene: PropScene) -> any PropDrawing { GarlandDrawing(scene: scene) }
}

/// The approved garland: a dark green twisted wire around the keyboard (swags in the back bezel,
/// down the sides, deeper swags onto the desk in front) with mini bulbs about every 7 units, each
/// with its glass, a hot core and a soft halo on the keyboard. A bulb's light (halo and core) and
/// its unlit dimming follow its brightness; only what changes is touched.
@MainActor
final class GarlandDrawing: PropDrawing {
    private struct Bulb {
        var glow: CALayer        // halo, under the wire
        var core: CAShapeLayer
        var dimmer: CAShapeLayer // darkens the glass when unlit
        var body: CAShapeLayer
        var shown: Double = -1
    }

    let parts: [PropPart]
    /// The wire's bounds (tests).
    let routeBounds: CGRect
    var bulbCount: Int { bulbs.count }
    private let group: CALayer
    private var bulbs: [Bulb] = []
    private var variant = -1

    init(scene: PropScene) {
        let c = scene.layout.canvas
        group = LayerKit.group(c)
        let pts = Self.route(scene.keyboard)
        let wirePath = CGMutablePath()
        wirePath.addLines(between: pts)
        routeBounds = wirePath.boundingBoxOfPath

        let halos = LayerKit.group(c)
        let shadow = LayerKit.shape(c, stroke: RGBA(0x000000, 0.28).cgColor, width: 0.9)
        var down = CGAffineTransform(translationX: 0.3, y: 0.9)
        shadow.path = wirePath.copy(using: &down); shadow.fillColor = nil; shadow.lineJoin = .round
        let wire = LayerKit.shape(c, stroke: RGBA(0x163521).cgColor, width: 0.9)
        wire.path = wirePath; wire.fillColor = nil; wire.lineJoin = .round
        let twist = LayerKit.shape(c, stroke: RGBA(0x3F6B4A, 0.5).cgColor, width: 0.3)
        twist.path = wirePath; twist.fillColor = nil; twist.lineDashPattern = [0.5, 0.7]
        let sockets = LayerKit.shape(c, fill: RGBA(0x1D4A2A).cgColor, stroke: RGBA(0x0E2414, 0.8).cgColor, width: 0.2)
        let glass = LayerKit.group(c)
        group.addSublayer(shadow)
        group.addSublayer(halos)
        group.addSublayer(wire)
        group.addSublayer(twist)
        group.addSublayer(sockets)
        group.addSublayer(glass)

        let socketPath = CGMutablePath()
        for b in Self.place(pts, around: scene.keyboard) {
            var t = CGAffineTransform(translationX: b.p.x, y: b.p.y).rotated(by: b.angle)
            let mid = CGPoint(x: 0, y: 2.8).applying(t)
            let glow = LayerKit.group(c)
            let outer = LayerKit.shape(c); outer.path = LayerKit.ellipse(mid, 4.6, 4.6)
            let inner = LayerKit.shape(c); inner.path = LayerKit.ellipse(mid, 2.9, 2.9)
            glow.addSublayer(outer); glow.addSublayer(inner)
            halos.addSublayer(glow)
            let body = LayerKit.shape(c); body.lineWidth = 0.25
            body.path = Self.drop.copy(using: &t)
            let dimmer = LayerKit.shape(c, fill: RGBA(0x000000).cgColor); dimmer.path = body.path
            let core = LayerKit.shape(c)
            core.path = CGPath(ellipseIn: CGRect(x: -0.62, y: 1.7, width: 0.95, height: 2.2), transform: &t)
            glass.addSublayer(body); glass.addSublayer(dimmer); glass.addSublayer(core)
            socketPath.addPath(CGPath(roundedRect: CGRect(x: -0.75, y: -0.2, width: 1.5, height: 1.45),
                                      cornerWidth: 0.35, cornerHeight: 0.35, transform: &t))
            bulbs.append(Bulb(glow: glow, core: core, dimmer: dimmer, body: body))
        }
        sockets.path = socketPath
        parts = [PropPart(anchor: .onKeyboard, layer: group)]
    }

    func apply(_ pose: PropPose) {
        if pose.variant != variant { recolor(pose.variant) }
        let mode = pose.variant % 10
        for i in bulbs.indices {
            let b = GarlandLights.brightness(mode: mode, bulb: i, count: bulbs.count, t: pose.clock)
            guard abs(b - bulbs[i].shown) > 0.02 else { continue }
            bulbs[i].shown = b
            bulbs[i].glow.opacity = Float(b)
            bulbs[i].core.opacity = Float(b)
            bulbs[i].dimmer.opacity = Float((1 - b) * 0.55)
        }
        group.opacity = Float(min(1, max(0, pose.shown)) * (1 - pose.leaving))
    }

    private func recolor(_ v: Int) {
        variant = v
        let set = GarlandLights.sets[min(max(v / 10, 0), GarlandLights.sets.count - 1)]
        for (i, b) in bulbs.enumerated() {
            let c = set[i % set.count]
            let halos = b.glow.sublayers as? [CAShapeLayer] ?? []
            halos.first?.fillColor = RGBA(c.glow, 0.13).cgColor
            halos.last?.fillColor = RGBA(c.glow, 0.2).cgColor
            b.body.fillColor = RGBA(c.body).cgColor
            b.body.strokeColor = RGBA(c.glow, 0.55).cgColor
            b.core.fillColor = RGBA(c.core, 0.9).cgColor
        }
    }

    // MARK: - Geometry (from the approved draft)

    /// A mini bulb pointing along +y from its socket at the origin.
    static let drop: CGPath = {
        let p = CGMutablePath()
        p.move(to: CGPoint(x: -0.95, y: 1.0))
        p.addCurve(to: CGPoint(x: 0, y: 4.7), control1: CGPoint(x: -1.3, y: 2.6), control2: CGPoint(x: -0.6, y: 4.2))
        p.addCurve(to: CGPoint(x: 0.95, y: 1.0), control1: CGPoint(x: 0.6, y: 4.2), control2: CGPoint(x: 1.3, y: 2.6))
        p.closeSubpath()
        return p
    }()

    /// The wire's route: small swags along the back edge in the bezel, down the sides, and deeper
    /// swags along the front edge hanging onto the desk.
    static func route(_ b: CGRect) -> [CGPoint] {
        var pts: [CGPoint] = []
        func lerp(_ a: CGPoint, _ z: CGPoint, _ t: CGFloat) -> CGPoint { CGPoint(x: a.x + (z.x - a.x) * t, y: a.y + (z.y - a.y) * t) }
        func quad(_ a: CGPoint, _ k: CGPoint, _ z: CGPoint) {
            for i in 0..<24 {
                let t = CGFloat(i) / 24, u = 1 - t
                pts.append(CGPoint(x: u * u * a.x + 2 * u * t * k.x + t * t * z.x, y: u * u * a.y + 2 * u * t * k.y + t * t * z.y))
            }
        }
        func swags(_ a: CGPoint, _ z: CGPoint, _ n: Int, _ sag: CGVector) {
            for k in 0..<n {
                let p0 = lerp(a, z, CGFloat(k) / CGFloat(n)), p1 = lerp(a, z, CGFloat(k + 1) / CGFloat(n))
                let m = lerp(p0, p1, 0.5)
                quad(p0, CGPoint(x: m.x + 2 * sag.dx, y: m.y + 2 * sag.dy), p1)
            }
        }
        let i: CGFloat = 1.9
        let tl = CGPoint(x: b.minX + i, y: b.minY + i), tr = CGPoint(x: b.maxX - i, y: b.minY + i)
        let br = CGPoint(x: b.maxX - i, y: b.maxY - 1.2), bl = CGPoint(x: b.minX + i, y: b.maxY - 1.2)
        swags(tl, tr, 6, CGVector(dx: 0, dy: 1.3))
        swags(tr, br, 1, CGVector(dx: 1.0, dy: 0))
        swags(br, bl, 4, CGVector(dx: 0, dy: 5.5))
        swags(bl, tl, 1, CGVector(dx: -1.0, dy: 0))
        pts.append(tl)
        return pts
    }

    /// Bulbs every 7 units along the wire, pointing away from the keyboard, each tipped a little.
    static func place(_ pts: [CGPoint], around keyboard: CGRect) -> [(p: CGPoint, angle: CGFloat)] {
        let spacing: CGFloat = 7.0
        let center = CGPoint(x: keyboard.midX, y: keyboard.midY)
        var placed: [(p: CGPoint, angle: CGFloat)] = []
        var carry: CGFloat = spacing / 2
        var tilt = SplitMix64(seed: 2030)
        for k in 1..<pts.count {
            let a = pts[k - 1], z = pts[k]
            let d = hypot(z.x - a.x, z.y - a.y)
            guard d > 0 else { continue }
            var s = carry
            while s <= d {
                let t = s / d
                let p = CGPoint(x: a.x + (z.x - a.x) * t, y: a.y + (z.y - a.y) * t)
                var n = CGVector(dx: -(z.y - a.y) / d, dy: (z.x - a.x) / d)
                if n.dx * (p.x - center.x) + n.dy * (p.y - center.y) < 0 { n = CGVector(dx: -n.dx, dy: -n.dy) }
                let tip = CGFloat(Double.random(in: -0.4...0.4, using: &tilt))
                placed.append((p, atan2(n.dy, n.dx) - .pi / 2 + tip))
                s += spacing
            }
            carry = s - d
        }
        return placed
    }
}
