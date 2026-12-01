import QuartzCore

public extension PropID {
    static let settledSnow = PropID("settledSnow")
}

/// Snow settling on the keyboard edge and the ear tips. Its fill is the ear caps' amount: it builds
/// over `earCycle` seconds, then the caps reset (the cat shakes them off when resting).
public struct SettledSnow: Prop {
    public static let earCycle: TimeInterval = 600

    public init() {}
    public var id: PropID { .settledSnow }
    public func state(_ facts: BrainFacts, at t: TimeInterval) -> Double? {
        guard let since = facts[Christmas.self].activeSince, facts.config.modules[ChristmasModule.snow] else { return nil }
        return (t - since).truncatingRemainder(dividingBy: Self.earCycle) / Self.earCycle
    }
    @MainActor public func makeDrawing(_ layout: CatLayout) -> any PropDrawing { SettledSnowDrawing(layout: layout) }
}

/// The signed-off settled snow: a soft bumpy drift along the keyboard's top edge (on the keyboard, under
/// the paws), and caps on the ear tips (on the ears, turning with them). The drift builds over
/// `driftTime` from when the snow first appeared; the caps follow the fill.
@MainActor
final class SettledSnowDrawing: PropDrawing {
    static let driftTime: TimeInterval = 1200

    let parts: [PropPart]
    /// The drift's white body (tests read its height).
    let drift: CAShapeLayer
    private let driftShadow: CAShapeLayer
    private let driftMask: CAShapeLayer
    private let caps: [(layer: CALayer, base: CGPoint)]
    private var firstClock: TimeInterval?
    private var drawnAmount: CGFloat = -1

    init(layout: CatLayout) {
        let c = layout.canvas
        let keyboardPart = LayerKit.group(c)
        driftShadow = LayerKit.shape(c, fill: Self.color(0x5A6F84, 0.22))
        drift = LayerKit.shape(c, fill: Self.color(0xFBFDFF))
        let cool = CAGradientLayer(); cool.frame = CGRect(origin: .zero, size: c)
        cool.startPoint = CGPoint(x: 0.5, y: 0); cool.endPoint = CGPoint(x: 0.5, y: 1)
        cool.colors = [Self.color(0xFFFFFF, 0), Self.color(0xB9CCDD, 0.35)]
        driftMask = CAShapeLayer(); driftMask.frame = CGRect(origin: .zero, size: c); cool.mask = driftMask
        keyboardPart.addSublayer(driftShadow); keyboardPart.addSublayer(drift); keyboardPart.addSublayer(cool)

        var caps: [(CALayer, CGPoint)] = []
        var parts = [PropPart(anchor: .onKeyboard, layer: keyboardPart)]
        for (anchor, cx, cy, tilt) in [(PropAnchor.leftEar, 72.4, 23.4, -0.5), (.rightEar, 127.6, 23.4, 0.5)] as [(PropAnchor, CGFloat, CGFloat, CGFloat)] {
            var t = CGAffineTransform(translationX: cx, y: cy).rotated(by: tilt).translatedBy(x: -cx, y: -cy)
            let cap = CGPath(ellipseIn: CGRect(x: cx - 3.2, y: cy - 1.8, width: 6.4, height: 3.2), transform: &t)
            let g = LayerKit.group(c)
            let shadow = LayerKit.shape(c, fill: Self.color(0x5A6F84, 0.22))
            var down = CGAffineTransform(translationX: 0, y: 0.7)
            shadow.path = cap.copy(using: &down)
            let white = LayerKit.shape(c, fill: Self.color(0xFBFDFF)); white.path = cap
            let capCool = CAGradientLayer(); capCool.frame = CGRect(origin: .zero, size: c)
            capCool.startPoint = CGPoint(x: 0.5, y: 0); capCool.endPoint = CGPoint(x: 0.5, y: 1)
            capCool.colors = [Self.color(0xFFFFFF, 0), Self.color(0xB9CCDD, 0.35)]
            let m = CAShapeLayer(); m.frame = CGRect(origin: .zero, size: c); m.path = cap; capCool.mask = m
            g.addSublayer(shadow); g.addSublayer(white); g.addSublayer(capCool)
            caps.append((g, CGPoint(x: cx, y: cy + 1.4)))
            parts.append(PropPart(anchor: anchor, layer: g))
        }
        self.caps = caps
        self.parts = parts
    }

    func apply(_ pose: PropPose) {
        let first = firstClock ?? pose.clock
        firstClock = first
        let amount = CGFloat(min(1, max(0, (pose.clock - first) / Self.driftTime)))
        if abs(amount - drawnAmount) > 0.002 {
            drawnAmount = amount
            let path = Self.driftPath(amount)
            drift.path = path
            driftMask.path = path
            var down = CGAffineTransform(translationX: 0, y: 0.7)
            driftShadow.path = path.copy(using: &down)
        }
        let s = CGFloat(min(max(pose.fill, 0), 1))
        for cap in caps {
            cap.layer.transform = s > 0.001 ? LayerKit.scale(s, s, about: cap.base) : CATransform3DMakeScale(0.0001, 0.0001, 1)
        }
        for part in parts { part.layer.opacity = Float(1 - pose.leaving) }
    }

    /// The signed-off drift's bumps, their heights scaled by how much snow has settled.
    static func driftPath(_ amount: CGFloat) -> CGPath {
        let snow = CGMutablePath()
        snow.move(to: CGPoint(x: 21, y: 108.6))
        var x: CGFloat = 21
        var k = 0
        while x < 179 {
            let w: CGFloat = 5 + CGFloat((k * 37) % 5)
            let h: CGFloat = (1.4 + CGFloat((k * 53) % 4) * 0.35) * amount
            snow.addQuadCurve(to: CGPoint(x: min(x + w, 179), y: 108.6), control: CGPoint(x: x + w / 2, y: 108.6 - h * 2))
            x += w; k += 1
        }
        snow.addLine(to: CGPoint(x: 179, y: 108.6 + amount))
        snow.addLine(to: CGPoint(x: 21, y: 108.6 + amount))
        snow.closeSubpath()
        return snow
    }

    static func color(_ hex: UInt32, _ a: CGFloat = 1) -> CGColor {
        CGColor(srgbRed: CGFloat((hex >> 16) & 0xFF) / 255, green: CGFloat((hex >> 8) & 0xFF) / 255,
                blue: CGFloat(hex & 0xFF) / 255, alpha: a)
    }
}
