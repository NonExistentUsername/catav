import QuartzCore

/// The headphones drawing, shared by the theme accessory and the Headphones module's prop, so
/// both look exactly alike. Canvas coordinates; colors from the theme's palette.
@MainActor
enum HeadphonesArt {
    static func layers(canvas: CGSize, palette p: CatPalette) -> [CALayer] {
        var out: [CALayer] = []
        let band = CGMutablePath()
        band.move(to: CGPoint(x: 68.5, y: 54))
        band.addCurve(to: CGPoint(x: 131.5, y: 54), control1: CGPoint(x: 66, y: 22), control2: CGPoint(x: 134, y: 22))
        let bandOuter = LayerKit.shape(canvas, stroke: p.accessoryAccent.cgColor, width: 5.0)
        bandOuter.path = band
        bandOuter.fillColor = nil
        let bandInner = LayerKit.shape(canvas, stroke: p.accessoryMain.cgColor, width: 3.6)
        bandInner.path = band
        bandInner.fillColor = nil
        out.append(bandOuter)
        out.append(bandInner)
        for (x, angle) in [(CGFloat(66), CGFloat(-0.25)), (CGFloat(134), CGFloat(0.25))] {
            let c = CGPoint(x: x, y: 50)
            let cup = LayerKit.shape(canvas, fill: p.accessoryMain.cgColor, stroke: p.accessoryAccent.cgColor, width: 0.8)
            let r = CGRect(x: c.x - 5, y: c.y - 8, width: 10, height: 16)
            var t = CGAffineTransform(translationX: c.x, y: c.y).rotated(by: angle).translatedBy(x: -c.x, y: -c.y)
            cup.path = CGPath(roundedRect: r, cornerWidth: 4.5, cornerHeight: 5, transform: &t)
            out.append(cup)
            let light = LayerKit.shape(canvas, fill: p.iris.cgColor)
            light.path = LayerKit.ellipse(c, 1.1, 1.1)
            out.append(light)
        }
        return out
    }
}
