import QuartzCore

public extension PropID {
    static let santaHat = PropID("santaHat")
}

/// The Santa hat, on the head while it's Christmas and the hat option is on.
public struct SantaHat: Prop {
    public init() {}
    public var id: PropID { .santaHat }
    public func state(_ facts: BrainFacts, at t: TimeInterval) -> Double? {
        facts[Christmas.self].activeSince != nil && facts.config.modules[ChristmasModule.hat] ? 1 : nil
    }
    @MainActor public func makeDrawing(_ layout: CatLayout) -> any PropDrawing { SantaHatDrawing(layout: layout) }
}

/// The signed-off Santa hat: a red cone flopping to the right with a fold, a soft arched fur brim
/// with a shadow, and a pom-pom; lit from the upper left. Pops in about the brim; leaves by lifting
/// and fading.
@MainActor
final class SantaHatDrawing: PropDrawing {
    static let anchor = CGPoint(x: 100, y: 37)
    static let lift: CGFloat = 8

    let parts: [PropPart]
    private let hat: CALayer

    init(layout: CatLayout) {
        hat = Self.hat(layout.canvas)
        parts = [PropPart(anchor: .head, layer: hat)]
    }

    func apply(_ pose: PropPose) {
        hat.transform = CATransform3DConcat(LayerKit.scale(pose.shown, pose.shown, about: Self.anchor),
                                            LayerKit.translation(0, -Self.lift * pose.leaving))
        hat.opacity = Float(1 - pose.leaving)
    }

    static func color(_ hex: UInt32, _ a: CGFloat = 1) -> CGColor {
        CGColor(srgbRed: CGFloat((hex >> 16) & 0xFF) / 255, green: CGFloat((hex >> 8) & 0xFF) / 255,
                blue: CGFloat(hex & 0xFF) / 255, alpha: a)
    }

    static func hat(_ c: CGSize) -> CALayer {
        let g = LayerKit.group(c)
        // Cone: from the brim up and over to a drooping tip on the right.
        let cone = CGMutablePath()
        cone.move(to: CGPoint(x: 83, y: 39))
        cone.addCurve(to: CGPoint(x: 118, y: 9), control1: CGPoint(x: 84, y: 22), control2: CGPoint(x: 100, y: 8))
        cone.addQuadCurve(to: CGPoint(x: 128, y: 17), control: CGPoint(x: 126, y: 9))
        cone.addCurve(to: CGPoint(x: 118, y: 35.5), control1: CGPoint(x: 120, y: 18), control2: CGPoint(x: 116, y: 26))
        cone.closeSubpath()
        let red = LayerKit.shape(c, fill: color(0xC72F38)); red.path = cone; g.addSublayer(red)
        let shade = CAGradientLayer(); shade.frame = CGRect(origin: .zero, size: c)
        shade.startPoint = CGPoint(x: 85 / c.width, y: 15 / c.height); shade.endPoint = CGPoint(x: 125 / c.width, y: 38 / c.height)
        shade.colors = [color(0xFFFFFF, 0.22), color(0xFFFFFF, 0), color(0x000000, 0), color(0x5A0E14, 0.42)]
        shade.locations = [0, 0.3, 0.55, 1]
        let m = CAShapeLayer(); m.frame = CGRect(origin: .zero, size: c); m.path = cone; shade.mask = m
        g.addSublayer(shade)
        // A soft fold where the tip droops.
        let fold = LayerKit.shape(c, stroke: color(0x7E1820, 0.45), width: 0.9)
        let fp = CGMutablePath(); fp.move(to: CGPoint(x: 112, y: 13.5)); fp.addQuadCurve(to: CGPoint(x: 119, y: 20), control: CGPoint(x: 118, y: 14))
        fold.path = fp; fold.fillColor = nil; fold.lineCap = .round; g.addSublayer(fold)
        // Brim: fluffy fur, tilted with the head's top, with a soft shadow under it.
        let shadow = LayerKit.shape(c, fill: color(0x2A1E1A, 0.28))
        let sp = CGMutablePath()
        sp.move(to: CGPoint(x: 80, y: 41.5))
        sp.addQuadCurve(to: CGPoint(x: 121, y: 38.5), control: CGPoint(x: 100, y: 37.8))
        sp.addLine(to: CGPoint(x: 121, y: 41.5))
        sp.addQuadCurve(to: CGPoint(x: 80, y: 44.5), control: CGPoint(x: 100, y: 41))
        sp.closeSubpath()
        shadow.path = sp
        g.addSublayer(shadow)
        // One soft band arched over the head, with a gently tufted edge (not separate balls).
        let fur = LayerKit.shape(c, fill: color(0xF6F1E8))
        let furPath = CGMutablePath()
        func edge(_ u: CGFloat, top: Bool) -> CGPoint {
            let x = 80 + 41 * u
            let arch = -2.6 * sin(u * .pi)             // follows the head's curve
            let tilt = -3.2 * u                          // the hat sits a little to the right
            let tuft = (top ? -1 : 1) * 0.55 * sin(u * 34) // small fluffy waves
            return CGPoint(x: x, y: 38.4 + arch + tilt + (top ? -3.1 : 3.1) + tuft)
        }
        furPath.move(to: edge(0, top: true))
        for k in 1...60 { furPath.addLine(to: edge(CGFloat(k) / 60, top: true)) }
        furPath.addQuadCurve(to: edge(1, top: false), control: CGPoint(x: 124.5, y: 34.2))
        for k in stride(from: 59, through: 0, by: -1) { furPath.addLine(to: edge(CGFloat(k) / 60, top: false)) }
        furPath.addQuadCurve(to: edge(0, top: true), control: CGPoint(x: 76.5, y: 38.4))
        furPath.closeSubpath()
        fur.path = furPath; g.addSublayer(fur)
        let furShade = CAGradientLayer(); furShade.frame = CGRect(origin: .zero, size: c)
        furShade.startPoint = CGPoint(x: 0.5, y: 33 / c.height); furShade.endPoint = CGPoint(x: 0.5, y: 42 / c.height)
        furShade.colors = [color(0xFFFFFF, 0.35), color(0xFFFFFF, 0), color(0x8C8074, 0.35)]
        furShade.locations = [0, 0.45, 1]
        let fm = CAShapeLayer(); fm.frame = CGRect(origin: .zero, size: c); fm.path = furPath; furShade.mask = fm
        g.addSublayer(furShade)
        // Pom-pom: a few overlapping puffs.
        let pom = LayerKit.shape(c, fill: color(0xF8F4EC))
        let pp = CGMutablePath()
        for (dx, dy, r) in [(0.0, 0.0, 4.2), (-2.2, -1.6, 2.8), (2.3, -1.2, 2.7), (1.6, 2.2, 2.6), (-2.0, 1.9, 2.5)] as [(CGFloat, CGFloat, CGFloat)] {
            pp.addPath(LayerKit.ellipse(CGPoint(x: 129 + dx, y: 18 + dy), r, r * 0.95))
        }
        pom.path = pp; g.addSublayer(pom)
        let pomShade = CAGradientLayer(); pomShade.frame = CGRect(origin: .zero, size: c)
        pomShade.startPoint = CGPoint(x: 125 / c.width, y: 13 / c.height); pomShade.endPoint = CGPoint(x: 133 / c.width, y: 23 / c.height)
        pomShade.colors = [color(0xFFFFFF, 0.5), color(0xFFFFFF, 0), color(0x8A7F74, 0.4)]
        pomShade.locations = [0, 0.45, 1]
        let pm = CAShapeLayer(); pm.frame = CGRect(origin: .zero, size: c); pm.path = pp; pomShade.mask = pm
        g.addSublayer(pomShade)
        return g
    }
}
