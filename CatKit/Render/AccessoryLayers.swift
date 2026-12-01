import QuartzCore

/// Accessories: headphones and glasses ride on the head; scarf and bow tie sit at the neck.
@MainActor
final class AccessoryLayers {
    let head: CALayer
    let neck: CALayer
    private let canvas: CGSize
    private let layout: CatLayout

    init(layout: CatLayout) {
        self.layout = layout
        canvas = layout.canvas
        head = LayerKit.group(layout.canvas)
        neck = LayerKit.group(layout.canvas)
    }

    func apply(_ accessory: Accessory, palette p: CatPalette) {
        head.sublayers?.forEach { $0.removeFromSuperlayer() }
        neck.sublayers?.forEach { $0.removeFromSuperlayer() }
        switch accessory {
        case .none: break
        case .headphones: buildHeadphones(p)
        case .glasses: buildGlasses(p)
        case .scarf: buildScarf(p)
        case .bowTie: buildBowTie(p)
        }
    }

    private func buildHeadphones(_ p: CatPalette) {
        let band = CGMutablePath()
        band.move(to: CGPoint(x: 68.5, y: 54))
        band.addCurve(to: CGPoint(x: 131.5, y: 54), control1: CGPoint(x: 66, y: 22), control2: CGPoint(x: 134, y: 22))
        let bandOuter = LayerKit.shape(canvas, stroke: p.accessoryAccent.cgColor, width: 4.6)
        bandOuter.path = band
        bandOuter.fillColor = nil
        let bandInner = LayerKit.shape(canvas, stroke: p.accessoryMain.cgColor, width: 3.0)
        bandInner.path = band
        bandInner.fillColor = nil
        head.addSublayer(bandOuter)
        head.addSublayer(bandInner)
        for x in [CGFloat(63.5), 136.5] {
            let cup = LayerKit.shape(canvas, fill: p.accessoryMain.cgColor, stroke: p.accessoryAccent.cgColor, width: 0.8)
            cup.path = CGPath(roundedRect: CGRect(x: x - 5, y: 52, width: 10, height: 16), cornerWidth: 4.5, cornerHeight: 5, transform: nil)
            head.addSublayer(cup)
            let light = LayerKit.shape(canvas, fill: p.iris.cgColor)
            light.path = LayerKit.ellipse(CGPoint(x: x, y: 60), 1.1, 1.1)
            head.addSublayer(light)
        }
    }

    private func buildGlasses(_ p: CatPalette) {
        let frame = LayerKit.shape(canvas, stroke: p.accessoryMain.cgColor, width: 1.3)
        let path = CGMutablePath()
        path.addPath(LayerKit.ellipse(layout.eyeL, 7.6, 7.4))
        path.addPath(LayerKit.ellipse(layout.eyeR, 7.6, 7.4))
        path.move(to: CGPoint(x: layout.eyeL.x + 7.6, y: layout.eyeL.y - 1))
        path.addQuadCurve(to: CGPoint(x: layout.eyeR.x - 7.6, y: layout.eyeR.y - 1), control: CGPoint(x: 100, y: layout.eyeL.y - 4))
        frame.path = path
        frame.fillColor = nil
        let lens = LayerKit.shape(canvas, fill: CGColor(gray: 1, alpha: 0.07))
        let lenses = CGMutablePath()
        lenses.addPath(LayerKit.ellipse(layout.eyeL, 7, 6.8))
        lenses.addPath(LayerKit.ellipse(layout.eyeR, 7, 6.8))
        lens.path = lenses
        head.addSublayer(lens)
        head.addSublayer(frame)
    }

    private func buildScarf(_ p: CatPalette) {
        let band = LayerKit.shape(canvas, fill: p.accessoryMain.cgColor, stroke: p.accessoryAccent.cgColor, width: 0.6)
        let path = CGMutablePath()
        path.move(to: CGPoint(x: 70, y: 86))
        path.addQuadCurve(to: CGPoint(x: 130, y: 86), control: CGPoint(x: 100, y: 99))
        path.addLine(to: CGPoint(x: 131, y: 94))
        path.addQuadCurve(to: CGPoint(x: 69, y: 94), control: CGPoint(x: 100, y: 108))
        path.closeSubpath()
        band.path = path
        let tail = LayerKit.shape(canvas, fill: p.accessoryAccent.cgColor)
        let t = CGMutablePath()
        t.move(to: CGPoint(x: 110, y: 96))
        t.addLine(to: CGPoint(x: 119, y: 94))
        t.addLine(to: CGPoint(x: 123, y: 116))
        t.addLine(to: CGPoint(x: 114, y: 117))
        t.closeSubpath()
        tail.path = t
        let stripes = LayerKit.shape(canvas, stroke: CGColor(gray: 1, alpha: 0.35), width: 1.1)
        let s = CGMutablePath()
        for y in [CGFloat(103), 109] {
            s.move(to: CGPoint(x: 112.5, y: y))
            s.addLine(to: CGPoint(x: 121, y: y - 1.5))
        }
        stripes.path = s
        neck.addSublayer(tail)
        neck.addSublayer(stripes)
        neck.addSublayer(band)
    }

    private func buildBowTie(_ p: CatPalette) {
        let c = CGPoint(x: 100, y: 93)
        let wings = LayerKit.shape(canvas, fill: p.accessoryMain.cgColor, stroke: p.accessoryAccent.cgColor, width: 0.6)
        let path = CGMutablePath()
        path.move(to: c)
        path.addQuadCurve(to: CGPoint(x: c.x - 10, y: c.y - 5.5), control: CGPoint(x: c.x - 4, y: c.y - 5))
        path.addQuadCurve(to: CGPoint(x: c.x - 10, y: c.y + 5.5), control: CGPoint(x: c.x - 12, y: c.y))
        path.addQuadCurve(to: c, control: CGPoint(x: c.x - 4, y: c.y + 5))
        path.addQuadCurve(to: CGPoint(x: c.x + 10, y: c.y - 5.5), control: CGPoint(x: c.x + 4, y: c.y - 5))
        path.addQuadCurve(to: CGPoint(x: c.x + 10, y: c.y + 5.5), control: CGPoint(x: c.x + 12, y: c.y))
        path.addQuadCurve(to: c, control: CGPoint(x: c.x + 4, y: c.y + 5))
        wings.path = path
        let knot = LayerKit.shape(canvas, fill: p.accessoryAccent.cgColor)
        knot.path = CGPath(roundedRect: CGRect(x: c.x - 2.6, y: c.y - 3, width: 5.2, height: 6), cornerWidth: 1.6, cornerHeight: 1.6, transform: nil)
        neck.addSublayer(wings)
        neck.addSublayer(knot)
    }
}
