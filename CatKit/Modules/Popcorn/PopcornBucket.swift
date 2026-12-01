import QuartzCore

public extension PropID {
    static let popcornBucket = PropID("popcornBucket")
}

/// The bucket is beside the keyboard for the whole viewing session, whatever the cat is doing;
/// during a bite a kernel rides in the left paw.
public struct PopcornBucket: Prop {
    public init() {}
    public var id: PropID { .popcornBucket }
    public func state(_ facts: BrainFacts, at t: TimeInterval) -> Double? {
        let p = facts[Popcorn.self]
        return p.settled(at: t) && p.snack == .popcorn ? p.fill : nil
    }
    @MainActor public func makeDrawing(_ layout: CatLayout) -> any PropDrawing { PopcornBucketDrawing(layout: layout) }
}

/// A striped popcorn bucket in the renderer's visual language: planes separated by value, soft
/// gradients, light from the upper left. Seen slightly from above, like the keyboard; its base hides
/// behind the keyboard's top edge. Canvas units (200 × 172, y down); colors are fixed across themes.
@MainActor
final class PopcornBucketDrawing: PropDrawing {
    static let cx: CGFloat = 43.5, rimY: CGFloat = 83.5, rx: CGFloat = 13, ry: CGFloat = 2.3
    static let baseY: CGFloat = 114, baseHalf: CGFloat = 9.2
    /// Pop-in scales about this point (the base, at the keyboard's edge).
    static let anchor = CGPoint(x: cx, y: 108)
    /// The held kernel sits on top of the left paw.
    static let heldOffset = CGVector(dx: -0.5, dy: -4)

    /// The bucket (scene) and the kernel in the left paw, shown while the cat holds it.
    let parts: [PropPart]
    let bucket: CALayer
    private let held: CALayer
    /// Per fill stage (full, half, nearly empty): the heap inside, and kernels spilling over the rim.
    private var heaps: [CALayer] = []
    private var spills: [CALayer] = []

    init(layout: CatLayout) {
        let c = CGSize(width: 200, height: 172)
        bucket = LayerKit.group(c)
        let paw = layout.restPawL
        held = Self.kernel(c, center: CGPoint(x: paw.x + Self.heldOffset.dx, y: paw.y + Self.heldOffset.dy),
                           r: 2.4, tone: 1, seed: 7)
        held.isHidden = true
        parts = [PropPart(anchor: .scene, layer: bucket), PropPart(anchor: .leftPaw, layer: held)]

        let inside = LayerKit.shape(c, fill: Self.color(0x3B1712))
        inside.path = LayerKit.ellipse(CGPoint(x: Self.cx, y: Self.rimY), Self.rx - 0.6, Self.ry - 0.4)
        bucket.addSublayer(inside)
        for stage in 0..<3 {
            let heap = LayerKit.group(c)
            for (i, k) in Self.kernels(stage).enumerated() {
                heap.addSublayer(Self.kernel(c, center: CGPoint(x: k.0, y: k.1), r: k.2, tone: k.3, seed: i))
            }
            heaps.append(heap)
            bucket.addSublayer(heap)
        }
        bucket.addSublayer(Self.wall(c))
        for l in Self.rim(c) { bucket.addSublayer(l) }
        for stage in 0..<3 {
            let spill = LayerKit.group(c)
            for (i, k) in Self.spill(stage).enumerated() {
                spill.addSublayer(Self.kernel(c, center: CGPoint(x: k.0, y: k.1), r: k.2, tone: k.3, seed: 40 + i))
            }
            spills.append(spill)
            bucket.addSublayer(spill)
        }
    }

    /// Full above 70 %, half above 20 %, else nearly empty.
    nonisolated static func stage(_ fill: Double) -> Int { fill > 0.7 ? 0 : fill > 0.2 ? 1 : 2 }

    func apply(_ pose: PropPose) {
        let stage = Self.stage(pose.fill)
        for i in 0..<3 {
            heaps[i].isHidden = i != stage
            spills[i].isHidden = i != stage
        }
        let sink = pose.drop + PropsLayer.slideDistance * pose.leaving * pose.leaving   // leaves behind the keyboard
        bucket.transform = CATransform3DConcat(LayerKit.scale(pose.shown, pose.shown, about: Self.anchor),
                                               LayerKit.translation(0, sink))
        held.isHidden = !pose.holding
    }

    // MARK: - Drawing (the art the user signed off)

    static func color(_ hex: UInt32, _ a: CGFloat = 1) -> CGColor {
        CGColor(srgbRed: CGFloat((hex >> 16) & 0xFF) / 255, green: CGFloat((hex >> 8) & 0xFF) / 255,
                blue: CGFloat(hex & 0xFF) / 255, alpha: a)
    }

    static func rimPoint(_ angle: CGFloat) -> CGPoint { CGPoint(x: cx + rx * cos(angle), y: rimY + ry * sin(angle)) }

    /// The outer wall: the near half of the rim oval down to a narrower base.
    static func wallPath() -> CGPath {
        let p = CGMutablePath()
        let steps = 32
        for k in 0...steps {
            let a = CGFloat(k) / CGFloat(steps) * .pi   // 0 → π along the near (lower) side
            let pt = CGPoint(x: cx + rx * cos(a), y: rimY + ry * sin(a))
            if k == 0 { p.move(to: pt) } else { p.addLine(to: pt) }
        }
        p.addLine(to: CGPoint(x: cx - baseHalf, y: baseY - 2))
        p.addQuadCurve(to: CGPoint(x: cx - baseHalf + 2, y: baseY), control: CGPoint(x: cx - baseHalf, y: baseY))
        p.addLine(to: CGPoint(x: cx + baseHalf - 2, y: baseY))
        p.addQuadCurve(to: CGPoint(x: cx + baseHalf, y: baseY - 2), control: CGPoint(x: cx + baseHalf, y: baseY))
        p.closeSubpath()
        return p
    }

    /// x on the wall at height y, for a fraction f across (0 left … 1 right).
    static func x(_ f: CGFloat, at y: CGFloat) -> CGFloat {
        let u = (y - rimY) / (baseY - rimY)
        let half = rx + (baseHalf - rx) * u
        return cx - half + 2 * half * f
    }

    /// Cream with red stripes, cylinder shading (lit from the upper left), the rim's soft shadow.
    static func wall(_ c: CGSize) -> CALayer {
        let wall = LayerKit.group(c)
        let mask = CAShapeLayer()
        mask.frame = CGRect(origin: .zero, size: c)
        mask.path = wallPath()
        wall.mask = mask
        let cream = LayerKit.shape(c, fill: color(0xF1E4CB))
        cream.path = wallPath()
        wall.addSublayer(cream)
        let stripes = LayerKit.shape(c, fill: color(0xC4433A))
        let sp = CGMutablePath()
        let n = 7
        for k in 0..<n where k % 2 == 0 {
            let f0 = CGFloat(k) / CGFloat(n), f1 = CGFloat(k + 1) / CGFloat(n)
            sp.move(to: CGPoint(x: x(f0, at: rimY - 3), y: rimY - 3))
            sp.addLine(to: CGPoint(x: x(f1, at: rimY - 3), y: rimY - 3))
            sp.addLine(to: CGPoint(x: x(f1, at: baseY + 1), y: baseY + 1))
            sp.addLine(to: CGPoint(x: x(f0, at: baseY + 1), y: baseY + 1))
            sp.closeSubpath()
        }
        stripes.path = sp
        wall.addSublayer(stripes)
        let shade = CAGradientLayer()
        shade.frame = CGRect(origin: .zero, size: c)
        shade.startPoint = CGPoint(x: (cx - rx) / c.width, y: 0.5)
        shade.endPoint = CGPoint(x: (cx + rx) / c.width, y: 0.5)
        shade.colors = [color(0xFFFFFF, 0.20), color(0xFFFFFF, 0.0), color(0x000000, 0.0), color(0x2A0E0A, 0.38)]
        shade.locations = [0, 0.3, 0.55, 1]
        wall.addSublayer(shade)
        let under = LayerKit.shape(c, fill: color(0x3A1410, 0.18))
        under.path = LayerKit.ellipse(CGPoint(x: cx, y: rimY + 1.2), rx, ry + 0.4)
        wall.addSublayer(under)
        return wall
    }

    /// A light band around the opening, slightly shaded on the far right.
    static func rim(_ c: CGSize) -> [CALayer] {
        let rim = LayerKit.shape(c, stroke: color(0xFBF4E6), width: 1.3)
        rim.path = LayerKit.ellipse(CGPoint(x: cx, y: rimY), rx, ry)
        rim.fillColor = nil
        let rimShade = LayerKit.shape(c, stroke: color(0x5A3A22, 0.25), width: 1.3)
        let arc = CGMutablePath()
        for k in 0...12 {
            let pt = rimPoint(-0.35 + CGFloat(k) / 12 * 0.9)
            if k == 0 { arc.move(to: pt) } else { arc.addLine(to: pt) }
        }
        rimShade.path = arc
        rimShade.fillColor = nil
        return [rim, rimShade]
    }

    /// (x, y, radius, tone 0 white · 1 cream · 2 butter), back to front.
    static func kernels(_ stage: Int) -> [(CGFloat, CGFloat, CGFloat, Int)] {
        switch stage {
        case 0: return [   // a dome: back row, middle, top, peak
            (32.6, 82.4, 2.6, 1), (37.4, 81.4, 2.8, 0), (42.6, 80.9, 2.9, 2), (47.8, 81.3, 2.8, 1), (52.8, 82.4, 2.5, 0),
            (35.2, 78.9, 2.7, 0), (40.2, 77.6, 2.9, 1), (45.6, 77.7, 2.8, 0), (50.4, 79.0, 2.6, 2),
            (38.0, 75.4, 2.6, 2), (43.2, 74.4, 2.7, 0), (48.0, 75.6, 2.5, 1),
            (42.4, 72.0, 2.4, 1),
            (34.4, 83.6, 2.5, 0), (40.4, 83.0, 2.7, 1), (46.4, 83.2, 2.6, 0), (51.4, 83.8, 2.3, 1)]
        case 1: return [
            (34.6, 82.9, 2.6, 1), (39.6, 81.6, 2.8, 0), (45.2, 81.4, 2.7, 2), (50.6, 82.6, 2.5, 1),
            (42.6, 79.6, 2.6, 0), (37.6, 83.8, 2.5, 0), (47.8, 84.0, 2.5, 1)]
        default: return [(37.2, 84.4, 2.3, 1), (45.4, 84.9, 1.9, 0), (50.2, 84.2, 1.5, 2)]
        }
    }

    static func spill(_ stage: Int) -> [(CGFloat, CGFloat, CGFloat, Int)] {
        switch stage {
        case 0: return [(36.8, 85.8, 2.3, 0), (49.2, 86.0, 2.2, 2)]
        case 1: return [(44.2, 86.1, 2.1, 1)]
        default: return []
        }
    }

    /// A popped kernel: irregular lobes, lit from the top left, a little shading underneath.
    static func kernel(_ c: CGSize, center: CGPoint, r: CGFloat, tone: Int, seed: Int) -> CALayer {
        let g = LayerKit.group(c)
        let s = CGFloat(seed)
        let lobes: [(CGFloat, CGFloat, CGFloat)] = [
            (0, 0, r * 0.82),
            (cos(s * 1.3) * r * 0.5, sin(s * 1.3) * r * 0.42 - r * 0.12, r * 0.64),
            (cos(s * 1.3 + 2.1) * r * 0.55, sin(s * 1.3 + 2.1) * r * 0.4 - r * 0.08, r * 0.6),
            (cos(s * 1.3 + 4.2) * r * 0.48, sin(s * 1.3 + 4.2) * r * 0.36, r * 0.54),
        ]
        let path = CGMutablePath()
        for (dx, dy, rr) in lobes { path.addPath(LayerKit.ellipse(CGPoint(x: center.x + dx, y: center.y + dy), rr, rr * 0.9)) }
        let fill: UInt32 = [0xFFF8EC, 0xF5E9CF, 0xF2D48A][tone]
        let base = LayerKit.shape(c, fill: color(fill))
        base.path = path
        g.addSublayer(base)
        let light = CAGradientLayer()
        light.frame = CGRect(origin: .zero, size: c)
        light.startPoint = CGPoint(x: (center.x - r) / c.width, y: (center.y - r) / c.height)
        light.endPoint = CGPoint(x: (center.x + r * 0.8) / c.width, y: (center.y + r) / c.height)
        light.colors = [color(0xFFFFFF, 0.6), color(0xFFFFFF, 0), color(0x7A5424, 0.32)]
        light.locations = [0, 0.42, 1]
        let m = CAShapeLayer()
        m.frame = CGRect(origin: .zero, size: c)
        m.path = path
        light.mask = m
        g.addSublayer(light)
        return g
    }
}
