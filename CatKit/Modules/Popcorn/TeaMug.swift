import QuartzCore

public extension PropID {
    static let teaMug = PropID("teaMug")
}

/// The winter tea mug: shown instead of the popcorn bucket when the session's snack is tea.
public struct TeaMug: Prop {
    public init() {}
    public var id: PropID { .teaMug }
    public func state(_ facts: BrainFacts, at t: TimeInterval) -> Double? {
        let p = facts[Popcorn.self]
        return p.settled(at: t) && p.snack == .tea ? p.fill : nil
    }
    @MainActor public func makeDrawing(_ layout: CatLayout) -> any PropDrawing { TeaMugDrawing(layout: layout) }
}

/// The winter tea mug: the art the user signed off (cream ceramic, a red band that wraps the cylinder,
/// a white snowflake, amber tea, three steam wisps), in the renderer's visual language. Drawn twice:
/// on the desk (scene) and in the left paw while a sip holds it. Colors are fixed across themes.
@MainActor
final class TeaMugDrawing: PropDrawing {
    nonisolated static let cx: CGFloat = 45, rimY: CGFloat = 90, rx: CGFloat = 8.6, ry: CGFloat = 2.1, baseY: CGFloat = 113
    /// Pop-in scales about the base, at the keyboard's edge.
    static let anchor = CGPoint(x: cx, y: 108)
    /// Where the paw grips the mug (the sip clip's reach point).
    nonisolated static let grip = CGPoint(x: 53, y: 98)

    let parts: [PropPart]
    private let rest: Mug
    private let held: Mug
    /// The resting mug's steam (tests).
    var wisps: [CAShapeLayer] { rest.wisps }

    init(layout: CatLayout) {
        let c = layout.canvas
        rest = Mug(canvas: c)
        held = Mug(canvas: c)
        let shift = CGPoint(x: layout.restPawL.x - Self.grip.x, y: layout.restPawL.y - Self.grip.y)
        held.group.transform = LayerKit.translation(shift.x, shift.y)
        let heldPart = LayerKit.group(c)
        heldPart.addSublayer(held.group)
        parts = [PropPart(anchor: .scene, layer: rest.group), PropPart(anchor: .leftPaw, layer: heldPart)]
    }

    func apply(_ pose: PropPose) {
        let sink = pose.drop + PropsLayer.slideDistance * pose.leaving * pose.leaving   // leaves behind the keyboard
        rest.group.transform = CATransform3DConcat(LayerKit.scale(pose.shown, pose.shown, about: Self.anchor),
                                                   LayerKit.translation(0, sink))
        rest.group.isHidden = pose.holding
        parts[1].layer.isHidden = !pose.holding
        for mug in [rest, held] { mug.update(fill: pose.fill, clock: pose.clock) }
    }

    /// One mug, built once; `update` moves the tea level and the steam.
    @MainActor
    final class Mug {
        let group: CALayer
        let wisps: [CAShapeLayer]
        private let wallShade: CAShapeLayer
        private let tea: CAShapeLayer
        private let shine: CAShapeLayer
        private let canvas: CGSize

        /// Each wisp's base, height, sway and weight (the signed-off draft), and its phase.
        private static let wispShapes: [(x: CGFloat, height: CGFloat, sway: CGFloat, width: CGFloat, phase: Double)] = [
            (cx - 3.0, 11, 2.2, 1.0, 0), (cx + 0.3, 17, -2.8, 1.35, 0.37), (cx + 3.4, 13, 2.6, 1.1, 0.71)]

        init(canvas c: CGSize) {
            canvas = c
            group = LayerKit.group(c)
            let cx = TeaMugDrawing.cx, rimY = TeaMugDrawing.rimY, rx = TeaMugDrawing.rx, ry = TeaMugDrawing.ry

            // Handle, on the far (left) side: a ceramic loop behind the body's edge.
            let handle = LayerKit.shape(c, stroke: Self.color(0xE6D9C4), width: 2.6)
            let hp = CGMutablePath()
            hp.move(to: CGPoint(x: cx - rx + 0.5, y: rimY + 4))
            hp.addCurve(to: CGPoint(x: cx - rx + 0.5, y: rimY + 13), control1: CGPoint(x: cx - rx - 7, y: rimY + 3.5),
                        control2: CGPoint(x: cx - rx - 7, y: rimY + 13.5))
            handle.path = hp; handle.fillColor = nil; handle.lineCap = .round
            group.addSublayer(handle)
            let handleShade = LayerKit.shape(c, stroke: Self.color(0x5A4632, 0.22), width: 1.1)
            let hs = CGMutablePath()
            hs.move(to: CGPoint(x: cx - rx - 4.6, y: rimY + 6.5))
            hs.addQuadCurve(to: CGPoint(x: cx - rx - 4.4, y: rimY + 11), control: CGPoint(x: cx - rx - 5.6, y: rimY + 9))
            handleShade.path = hs; handleShade.fillColor = nil; handleShade.lineCap = .round
            group.addSublayer(handleShade)

            // Inside: the far inner wall, then the tea surface (lower as it runs low).
            let inside = LayerKit.shape(c, fill: Self.color(0xCFC0A8))
            inside.path = LayerKit.ellipse(CGPoint(x: cx, y: rimY), rx - 0.5, ry - 0.3)
            group.addSublayer(inside)
            wallShade = LayerKit.shape(c, fill: Self.color(0x8F7B62))
            wallShade.path = LayerKit.ellipse(CGPoint(x: cx + 0.8, y: rimY - 0.2), rx - 1.2, ry - 0.6)
            group.addSublayer(wallShade)
            tea = LayerKit.shape(c, fill: Self.color(0x7A3E17))
            group.addSublayer(tea)
            shine = LayerKit.shape(c, fill: Self.color(0xD08A4A, 0.55))
            group.addSublayer(shine)

            // Body: cream ceramic, a deep red band wrapping the cylinder with a white snowflake, shading.
            let body = LayerKit.group(c)
            let mask = CAShapeLayer(); mask.frame = CGRect(origin: .zero, size: c); mask.path = Self.bodyPath(); body.mask = mask
            let cream = LayerKit.shape(c, fill: Self.color(0xF3EADB)); cream.path = Self.bodyPath(); body.addSublayer(cream)
            let band = LayerKit.shape(c, fill: Self.color(0xB5303A))
            let bp = CGMutablePath()
            let bandTop = rimY + 4.2, bandBottom = rimY + 8.8
            for k in 0...32 {
                let a = .pi - CGFloat(k) / 32 * .pi
                let pt = CGPoint(x: cx + (rx + 0.5) * cos(a), y: bandTop + ry * sin(a))
                if k == 0 { bp.move(to: pt) } else { bp.addLine(to: pt) }
            }
            for k in 0...32 {
                let a = CGFloat(k) / 32 * .pi
                bp.addLine(to: CGPoint(x: cx + (rx + 0.5) * cos(a), y: bandBottom + ry * sin(a)))
            }
            bp.closeSubpath()
            band.path = bp
            body.addSublayer(band)
            let flake = LayerKit.shape(c, stroke: Self.color(0xFFF8EE), width: 0.55)
            let fp = CGMutablePath(); let fc = CGPoint(x: cx + 1.5, y: rimY + 6.5 + ry * 0.95)
            for k in 0..<6 {
                let a = CGFloat(k) * .pi / 3 + .pi / 2
                let tip = CGPoint(x: fc.x + cos(a) * 1.8, y: fc.y + sin(a) * 1.8)
                fp.move(to: fc); fp.addLine(to: tip)
                let mid = CGPoint(x: fc.x + cos(a) * 1.15, y: fc.y + sin(a) * 1.15)
                for side in [-1.0, 1.0] {
                    let b = a + CGFloat(side) * 0.75
                    fp.move(to: mid); fp.addLine(to: CGPoint(x: mid.x + cos(b) * 0.65, y: mid.y + sin(b) * 0.65))
                }
            }
            flake.path = fp; flake.lineCap = .round; body.addSublayer(flake)
            let shade = CAGradientLayer(); shade.frame = CGRect(origin: .zero, size: c)
            shade.startPoint = CGPoint(x: (cx - rx) / c.width, y: 0.5); shade.endPoint = CGPoint(x: (cx + rx) / c.width, y: 0.5)
            shade.colors = [Self.color(0xFFFFFF, 0.32), Self.color(0xFFFFFF, 0), Self.color(0x000000, 0), Self.color(0x2E2016, 0.34)]
            shade.locations = [0, 0.32, 0.58, 1]
            body.addSublayer(shade)
            let underRim = LayerKit.shape(c, fill: Self.color(0x4A3424, 0.14))
            underRim.path = LayerKit.ellipse(CGPoint(x: cx, y: rimY + 1.1), rx, ry + 0.4)
            body.addSublayer(underRim)
            group.addSublayer(body)

            // Rim: a light lip.
            let rim = LayerKit.shape(c, stroke: Self.color(0xFFFBF4), width: 1.0)
            rim.path = LayerKit.ellipse(CGPoint(x: cx, y: rimY), rx, ry); rim.fillColor = nil
            group.addSublayer(rim)

            // Steam: three soft wisps, each fading as it rises.
            var wisps: [CAShapeLayer] = []
            for w in Self.wispShapes {
                let wisp = LayerKit.shape(c, stroke: Self.color(0xFFFFFF, 0.55), width: w.width)
                wisp.fillColor = nil; wisp.lineCap = .round
                let top = rimY - 1.5 - w.height
                let fade = CAGradientLayer(); fade.frame = CGRect(origin: .zero, size: c)
                fade.startPoint = CGPoint(x: 0.5, y: (rimY - 1) / c.height); fade.endPoint = CGPoint(x: 0.5, y: top / c.height)
                fade.colors = [Self.color(0xFFFFFF, 1), Self.color(0xFFFFFF, 0)]
                let holder = LayerKit.group(c); holder.addSublayer(wisp); holder.mask = fade
                group.addSublayer(holder)
                wisps.append(wisp)
            }
            self.wisps = wisps
            update(fill: 1, clock: 0)
        }

        /// The tea level from the fill (gone when empty), and the steam swaying and breathing over time.
        func update(fill: Double, clock: TimeInterval) {
            let cx = TeaMugDrawing.cx, rimY = TeaMugDrawing.rimY, rx = TeaMugDrawing.rx, ry = TeaMugDrawing.ry
            let u = CGFloat(1 - min(max(fill, 0), 1))
            wallShade.opacity = Float(0.25 + 0.3 * u)
            tea.isHidden = fill <= 0
            shine.isHidden = fill <= 0
            let surfaceY = rimY + 0.35 + 0.75 * u, surfaceRx = rx - 1.2 - 1.8 * u, surfaceRy = ry - 0.55 - 0.5 * u
            tea.path = LayerKit.ellipse(CGPoint(x: cx + 0.6 * u, y: surfaceY), surfaceRx, surfaceRy)
            shine.path = LayerKit.ellipse(CGPoint(x: cx - surfaceRx * 0.35, y: surfaceY - 0.2), surfaceRx * 0.3, 0.42)
            for (wisp, w) in zip(wisps, Self.wispShapes) {
                let phase = 2 * Double.pi * (clock / 2.6 + w.phase)
                let sway = w.sway + 1.5 * CGFloat(sin(phase))
                let rise = 1.2 * CGFloat(sin(phase * 0.5))
                let x0 = w.x, top = rimY - 1.5 - w.height - rise
                let path = CGMutablePath()
                path.move(to: CGPoint(x: x0, y: rimY - 1.5))
                path.addCurve(to: CGPoint(x: x0 - sway * 0.4, y: top),
                              control1: CGPoint(x: x0 + sway, y: rimY - 1.5 - w.height * 0.35),
                              control2: CGPoint(x: x0 - sway, y: rimY - 1.5 - w.height * 0.7))
                wisp.path = path
                wisp.opacity = Float(0.8 + 0.2 * sin(phase + 1))
            }
        }

        static func color(_ hex: UInt32, _ a: CGFloat = 1) -> CGColor {
            CGColor(srgbRed: CGFloat((hex >> 16) & 0xFF) / 255, green: CGFloat((hex >> 8) & 0xFF) / 255,
                    blue: CGFloat(hex & 0xFF) / 255, alpha: a)
        }

        /// The mug's body: a straight cylinder (the rim oval's near half down to a base of the same width).
        static func bodyPath() -> CGPath {
            let cx = TeaMugDrawing.cx, rimY = TeaMugDrawing.rimY, rx = TeaMugDrawing.rx, ry = TeaMugDrawing.ry
            let baseY = TeaMugDrawing.baseY
            let p = CGMutablePath()
            for k in 0...32 {
                let a = CGFloat(k) / 32 * .pi
                let pt = CGPoint(x: cx + rx * cos(a), y: rimY + ry * sin(a))
                if k == 0 { p.move(to: pt) } else { p.addLine(to: pt) }
            }
            p.addLine(to: CGPoint(x: cx - rx, y: baseY - 2))
            p.addQuadCurve(to: CGPoint(x: cx - rx + 2, y: baseY), control: CGPoint(x: cx - rx, y: baseY))
            p.addLine(to: CGPoint(x: cx + rx - 2, y: baseY))
            p.addQuadCurve(to: CGPoint(x: cx + rx, y: baseY - 2), control: CGPoint(x: cx + rx, y: baseY))
            p.closeSubpath()
            return p
        }
    }
}
