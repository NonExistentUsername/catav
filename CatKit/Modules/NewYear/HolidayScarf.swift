import QuartzCore

public extension PropID {
    static let holidayScarf = PropID("holidayScarf")
}

/// A knitted holiday scarf while New Year's decorations are up and Holiday scarf is on. Worn at the
/// neck, it stands in for the theme's scarf or bow tie.
public struct HolidayScarf: Prop {
    public init() {}
    public var id: PropID { .holidayScarf }
    public func state(_ facts: BrainFacts, at t: TimeInterval) -> Double? {
        NewYearModule.decorated(facts) && facts.config.modules[NewYearModule.scarf] ? 1 : nil
    }
    @MainActor public func makeDrawing(_ scene: PropScene) -> any PropDrawing { HolidayScarfDrawing(layout: scene.layout) }
}

/// The approved scarf: red, with a white Fair Isle band of green diamonds, a row of tiny
/// snowflakes, knit stitches, ribbed edges, a soft sheen from the upper left, a knot and a striped
/// tail down the chest. Pops in about the knot; leaves by fading.
@MainActor
final class HolidayScarfDrawing: PropDrawing {
    static let knot = CGPoint(x: 100, y: 97)

    let parts: [PropPart]
    private let scarf: CALayer

    init(layout: CatLayout) {
        scarf = Self.scarf(layout.canvas)
        parts = [PropPart(anchor: .neck, layer: scarf)]
    }

    func apply(_ pose: PropPose) {
        let s = pose.shown
        scarf.transform = LayerKit.scale(s, s, about: Self.knot)
        scarf.opacity = Float(1 - pose.leaving)
    }

    /// A knitted holiday scarf on the theme scarf's wrap: red with a white Fair Isle band of green
    /// diamonds, a row of tiny snowflakes, knit stitches, a knot and a striped tail down the chest.
    static func scarf(_ c: CGSize) -> CALayer {
        let red: UInt32 = 0xB9222D, deep: UInt32 = 0x781019, cream: UInt32 = 0xF5EFE4, green: UInt32 = 0x1D7A3D
        let top = (CGPoint(x: 78.5, y: 86.5), CGPoint(x: 100, y: 97), CGPoint(x: 121.5, y: 86.5))
        let bot = (CGPoint(x: 79, y: 93.5), CGPoint(x: 100, y: 105), CGPoint(x: 121, y: 93.5))
        func mix(_ a: CGPoint, _ b: CGPoint, _ f: CGFloat) -> CGPoint { CGPoint(x: a.x + (b.x - a.x) * f, y: a.y + (b.y - a.y) * f) }
        func row(_ f: CGFloat) -> (CGPoint, CGPoint, CGPoint) { (mix(top.0, bot.0, f), mix(top.1, bot.1, f), mix(top.2, bot.2, f)) }
        func at(_ f: CGFloat, _ t: CGFloat) -> CGPoint {
            let r = row(f), u = 1 - t
            return CGPoint(x: u * u * r.0.x + 2 * u * t * r.1.x + t * t * r.2.x, y: u * u * r.0.y + 2 * u * t * r.1.y + t * t * r.2.y)
        }
        func strip(_ f0: CGFloat, _ f1: CGFloat) -> CGPath {
            let a = row(f0), b = row(f1)
            let p = CGMutablePath()
            p.move(to: a.0); p.addQuadCurve(to: a.2, control: a.1)
            p.addLine(to: b.2); p.addQuadCurve(to: b.0, control: b.1)
            p.closeSubpath()
            return p
        }
        let g = LayerKit.group(c)

        // The tail first, so the wrap and knot overlap its top.
        let tailPath = CGMutablePath()
        tailPath.move(to: CGPoint(x: 97.2, y: 98.5)); tailPath.addLine(to: CGPoint(x: 105.2, y: 98.2))
        tailPath.addQuadCurve(to: CGPoint(x: 106.4, y: 109), control: CGPoint(x: 106.2, y: 103.5))
        tailPath.addLine(to: CGPoint(x: 96.6, y: 109.4))
        tailPath.addQuadCurve(to: CGPoint(x: 97.2, y: 98.5), control: CGPoint(x: 96.4, y: 103.8))
        tailPath.closeSubpath()
        let tail = LayerKit.shape(c, fill: RGBA(red).cgColor, stroke: RGBA(deep, 0.7).cgColor, width: 0.4); tail.path = tailPath
        g.addSublayer(tail)
        let tailBands = CGMutablePath()
        tailBands.addRect(CGRect(x: 96, y: 102.6, width: 11, height: 2.6))
        let tb = LayerKit.shape(c, fill: RGBA(cream).cgColor); tb.path = tailBands
        let tbm = LayerKit.shape(c, fill: RGBA(0).cgColor); tbm.path = tailPath; tb.mask = tbm
        g.addSublayer(tb)
        let tailGreen = CGMutablePath()
        tailGreen.addRect(CGRect(x: 96, y: 106.0, width: 11, height: 0.9))
        let tg = LayerKit.shape(c, fill: RGBA(green).cgColor); tg.path = tailGreen
        let tgm = LayerKit.shape(c, fill: RGBA(0).cgColor); tgm.path = tailPath; tg.mask = tgm
        g.addSublayer(tg)
        g.addSublayer(snowflake(c, at: CGPoint(x: 101.5, y: 103.9), r: 1.05, color: RGBA(green).cgColor))

        // The wrap.
        let band = LayerKit.shape(c, fill: RGBA(red).cgColor); band.path = strip(0, 1)
        g.addSublayer(band)
        let fairIsle = LayerKit.shape(c, fill: RGBA(cream).cgColor); fairIsle.path = strip(0.42, 0.7)
        g.addSublayer(fairIsle)
        let diamonds = CGMutablePath(), dots = CGMutablePath()
        for k in 0..<15 {
            let t = 0.05 + CGFloat(k) * 0.064
            let p = at(0.56, t)
            if k % 2 == 0 {
                diamonds.move(to: CGPoint(x: p.x, y: p.y - 0.85)); diamonds.addLine(to: CGPoint(x: p.x + 0.85, y: p.y))
                diamonds.addLine(to: CGPoint(x: p.x, y: p.y + 0.85)); diamonds.addLine(to: CGPoint(x: p.x - 0.85, y: p.y))
                diamonds.closeSubpath()
            } else {
                dots.addPath(LayerKit.ellipse(p, 0.38, 0.38))
            }
        }
        let dl = LayerKit.shape(c, fill: RGBA(green).cgColor); dl.path = diamonds; g.addSublayer(dl)
        let dd = LayerKit.shape(c, fill: RGBA(red).cgColor); dd.path = dots; g.addSublayer(dd)
        for k in 0..<7 {
            let t = 0.1 + CGFloat(k) * 0.133
            g.addSublayer(snowflake(c, at: at(0.86, t), r: 0.8, color: RGBA(cream, 0.95).cgColor))
        }
        // Knit stitches on the red rows.
        let knit = CGMutablePath()
        for f in [0.18, 0.3] as [CGFloat] {
            var t: CGFloat = 0.03
            while t < 0.98 {
                let p = at(f, t)
                knit.move(to: CGPoint(x: p.x - 0.55, y: p.y - 0.4)); knit.addLine(to: CGPoint(x: p.x, y: p.y + 0.45))
                knit.addLine(to: CGPoint(x: p.x + 0.55, y: p.y - 0.4))
                t += 0.045
            }
        }
        let kl = LayerKit.shape(c, stroke: RGBA(deep, 0.45).cgColor, width: 0.3); kl.path = knit; kl.fillColor = nil
        g.addSublayer(kl)
        // Ribbed edges.
        let edges = CGMutablePath()
        edges.move(to: bot.0); edges.addQuadCurve(to: bot.2, control: bot.1)
        let el = LayerKit.shape(c, stroke: RGBA(deep, 0.75).cgColor, width: 0.55); el.path = edges; el.fillColor = nil
        g.addSublayer(el)
        // Light from the upper left: a soft sheen across the wrap, darker toward the right and under the chin.
        let sheen = CAGradientLayer(); sheen.frame = CGRect(origin: .zero, size: c)
        sheen.startPoint = CGPoint(x: 0.39, y: 0.5); sheen.endPoint = CGPoint(x: 0.61, y: 0.5)
        sheen.colors = [RGBA(0xFFFFFF, 0.14).cgColor, RGBA(0xFFFFFF, 0).cgColor, RGBA(0x000000, 0.18).cgColor]
        let sm = LayerKit.shape(c, fill: RGBA(0).cgColor); sm.path = strip(0, 1); sheen.mask = sm
        g.addSublayer(sheen)

        // The knot.
        let knotRect = CGRect(x: 97.4, y: 94.2, width: 9.4, height: 6.0)
        let knot = LayerKit.shape(c, fill: RGBA(red).cgColor, stroke: RGBA(deep, 0.8).cgColor, width: 0.45)
        knot.path = CGPath(roundedRect: knotRect, cornerWidth: 2.4, cornerHeight: 2.4, transform: nil)
        g.addSublayer(knot)
        let ks = LayerKit.shape(c, fill: RGBA(cream).cgColor)
        ks.path = CGPath(roundedRect: CGRect(x: 97.6, y: 96.4, width: 9.0, height: 1.6), cornerWidth: 0.5, cornerHeight: 0.5, transform: nil)
        g.addSublayer(ks)
        let kfold = LayerKit.shape(c, stroke: RGBA(deep, 0.55).cgColor, width: 0.35); kfold.fillColor = nil
        let kf = CGMutablePath(); kf.move(to: CGPoint(x: 99.6, y: 94.6)); kf.addQuadCurve(to: CGPoint(x: 100.2, y: 99.8), control: CGPoint(x: 98.8, y: 97.2))
        kfold.path = kf; g.addSublayer(kfold)

        let mask = LayerKit.shape(c, fill: CGColor(gray: 0, alpha: 1))
        let bodyPath = CatRenderer.bodyPath
        mask.path = bodyPath.union(bodyPath.copy(strokingWithWidth: 1.6, lineCap: .round, lineJoin: .round, miterLimit: 4))
        g.mask = mask
        return g
    }

    static func snowflake(_ c: CGSize, at p: CGPoint, r: CGFloat, color: CGColor) -> CALayer {
        let s = LayerKit.shape(c, stroke: color, width: 0.28)
        let path = CGMutablePath()
        for k in 0..<3 {
            let a = CGFloat(k) * .pi / 3 + .pi / 2
            path.move(to: CGPoint(x: p.x - cos(a) * r, y: p.y - sin(a) * r))
            path.addLine(to: CGPoint(x: p.x + cos(a) * r, y: p.y + sin(a) * r))
        }
        s.path = path; s.fillColor = nil; s.lineCap = .round
        return s
    }
}
