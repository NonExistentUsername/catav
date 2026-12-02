// The Core Graphics oracle for `catav-draw`'s rasterizer (tests/primitives.rs).
//
// Renders each primitive case the way catsnap renders the cat: a layer tree in canvas units
// (every part layer canvas-sized and anchored at the origin, as `LayerKit` builds them) under a
// `scale(k, −k)` canvas, drawn with `CALayer.render(in:)` into an sRGB, 8-bit, premultiplied
// bitmap at scale 2. Each case is 32 × 32 pt, so 64 × 64 px. Also dumps the elements of the
// `CGPath`s that `catav_draw::path` reproduces, into `cg/paths.txt`.
//
// Run from anywhere: `swift rust/catav-draw/tests/data/cg_refs.swift`. Writes next to itself.
// Stand-alone on purpose: it doesn't import CatKit, and the app is never touched.

import AppKit
import ImageIO
import QuartzCore
import UniformTypeIdentifiers

let here = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
let out = here.appendingPathComponent("cg")
try FileManager.default.createDirectory(at: out, withIntermediateDirectories: true)

let canvasSize = CGSize(width: 200, height: 172)
let side: CGFloat = 32   // points; 64 px at scale 2

// MARK: - LayerKit, as the app has it

func configure(_ l: CALayer) {
    l.anchorPoint = .zero
    l.frame = CGRect(origin: .zero, size: canvasSize)
}

func group() -> CALayer {
    let l = CALayer()
    configure(l)
    return l
}

func shape(_ path: CGPath, fill: CGColor? = nil, stroke: CGColor? = nil, width: CGFloat = 0) -> CAShapeLayer {
    let l = CAShapeLayer()
    configure(l)
    l.path = path
    l.fillColor = fill
    l.strokeColor = stroke
    l.lineWidth = width
    l.lineCap = .round
    l.lineJoin = .round
    return l
}

func gradient(frame: CGRect, start: CGPoint, end: CGPoint, colors: [CGColor], locations: [NSNumber]?) -> CAGradientLayer {
    let g = CAGradientLayer()
    g.anchorPoint = .zero
    g.frame = frame
    g.startPoint = start
    g.endPoint = end
    g.colors = colors
    g.locations = locations
    return g
}

func rotation(_ angle: CGFloat, about p: CGPoint) -> CATransform3D {
    var t = CATransform3DMakeTranslation(-p.x, -p.y, 0)
    t = CATransform3DConcat(t, CATransform3DMakeRotation(angle, 0, 0, 1))
    return CATransform3DConcat(t, CATransform3DMakeTranslation(p.x, p.y, 0))
}

func scale(_ sx: CGFloat, _ sy: CGFloat, about p: CGPoint) -> CATransform3D {
    var t = CATransform3DMakeTranslation(-p.x, -p.y, 0)
    t = CATransform3DConcat(t, CATransform3DMakeScale(sx, sy, 1))
    return CATransform3DConcat(t, CATransform3DMakeTranslation(p.x, p.y, 0))
}

func ellipse(_ c: CGPoint, _ rx: CGFloat, _ ry: CGFloat) -> CGPath {
    CGPath(ellipseIn: CGRect(x: c.x - rx, y: c.y - ry, width: 2 * rx, height: 2 * ry), transform: nil)
}

func setContentsScale(_ layer: CALayer, _ s: CGFloat) {
    layer.contentsScale = s
    layer.sublayers?.forEach { setContentsScale($0, s) }
    if let m = layer.mask { setContentsScale(m, s) }
}

/// The app's `RGBA(hex, alpha).cgColor`: sRGB components.
func rgb(_ hex: UInt32, _ a: CGFloat = 1) -> CGColor {
    let r = CGFloat((hex >> 16) & 0xFF) / 255, g = CGFloat((hex >> 8) & 0xFF) / 255, b = CGFloat(hex & 0xFF) / 255
    return CGColor(colorSpace: CGColorSpace(name: CGColorSpace.sRGB)!, components: [r, g, b, a])!
}

// MARK: - Shapes shared with the cat

/// `CatRenderer.headPath`: the head ellipse ∪ two cheek tufts (mirrored, so wound oppositely).
func headPath() -> CGPath {
    let head = ellipse(CGPoint(x: 100, y: 62), 32, 27)
    let tufts = CGMutablePath()
    for s in [CGFloat(-1), 1] {
        tufts.move(to: CGPoint(x: 100 + s * 29.5, y: 66))
        tufts.addLine(to: CGPoint(x: 100 + s * 35.0, y: 72.5))
        tufts.addLine(to: CGPoint(x: 100 + s * 30.6, y: 73.2))
        tufts.addLine(to: CGPoint(x: 100 + s * 32.6, y: 77.6))
        tufts.addLine(to: CGPoint(x: 100 + s * 26, y: 79))
        tufts.closeSubpath()
    }
    return head.union(tufts)
}

/// `LayerKit.mitten`, unchanged.
func mitten(center c: CGPoint, along u: CGPoint, rx: CGFloat, ry: CGFloat) -> CGPath {
    let angle = atan2(u.y, u.x) - .pi / 2
    var t = CGAffineTransform(translationX: c.x, y: c.y).rotated(by: angle)
    let base = CGPath(ellipseIn: CGRect(x: -rx, y: -ry, width: 2 * rx, height: 2 * ry), transform: &t)
    let v = CGPoint(x: -u.y, y: u.x)
    let toes = CGMutablePath()
    for (dv, du) in [(-0.55, 0.62), (0.0, 0.80), (0.55, 0.62)] as [(CGFloat, CGFloat)] {
        let tc = CGPoint(x: c.x + v.x * (dv * rx) + u.x * (du * ry), y: c.y + v.y * (dv * rx) + u.y * (du * ry))
        toes.addPath(ellipse(tc, 0.34 * rx, 0.34 * rx))
    }
    return base.union(toes)
}

func mitten() -> CGPath {
    let len = (0.3 * 0.3 + 1.0).squareRoot()
    return mitten(center: CGPoint(x: 13, y: 12), along: CGPoint(x: 0.3 / len, y: -1 / len), rx: 7, ry: 6)
}

func limb() -> CGPath {
    let p = CGMutablePath()
    p.addLines(between: [CGPoint(x: 9, y: 30), CGPoint(x: 11.5, y: 16), CGPoint(x: 15.5, y: 16.5), CGPoint(x: 19, y: 30)])
    p.closeSubpath()
    return p
}

/// The open mouth of `CatRenderer.apply`, centered on `cx` with its top edge at `top`.
func mouth(_ mo: CGFloat, cx: CGFloat, top: CGFloat) -> CGPath {
    let a = 3 + 4 * mo, b = 2 + 2.4 * mo, hgt = 1.5 + 8.5 * mo
    let r = min(2.5, hgt / 2.5)
    let tl = CGPoint(x: cx - a, y: top), tr = CGPoint(x: cx + a, y: top)
    let br = CGPoint(x: cx + b, y: top + hgt), bl = CGPoint(x: cx - b, y: top + hgt)
    let m = CGMutablePath()
    m.move(to: CGPoint(x: cx, y: top))
    m.addArc(tangent1End: tr, tangent2End: br, radius: r)
    m.addArc(tangent1End: br, tangent2End: bl, radius: r)
    m.addArc(tangent1End: bl, tangent2End: tl, radius: r)
    m.addArc(tangent1End: tl, tangent2End: tr, radius: r)
    m.closeSubpath()
    return m
}

/// The food bowl's rim highlight (`RoutineProps.swift`): a unit arc under a non-uniform scale.
func rimArc(_ rim: CGRect) -> CGPath {
    let rl = CGMutablePath()
    rl.addArc(center: CGPoint(x: rim.midX, y: rim.midY), radius: 1, startAngle: .pi * 1.05, endAngle: .pi * 1.6, clockwise: false,
              transform: CGAffineTransform(translationX: rim.midX, y: rim.midY).scaledBy(x: rim.width / 2, y: rim.height / 2)
                .translatedBy(x: -rim.midX, y: -rim.midY))
    return rl
}

func longArc() -> CGPath {
    let p = CGMutablePath()
    p.addArc(center: CGPoint(x: 13, y: 21), radius: 5, startAngle: 0.2, endAngle: 2.6, clockwise: true)
    return p
}

let bowlRim = CGRect(x: 2.5, y: 4.2, width: 21.3, height: 7.4)

// MARK: - Rendering

func writePNG(_ image: CGImage, to url: URL) {
    guard let dest = CGImageDestinationCreateWithURL(url as CFURL, UTType.png.identifier as CFString, 1, nil) else { return }
    CGImageDestinationAddImage(dest, image, nil)
    CGImageDestinationFinalize(dest)
}

/// Renders one case: `build` adds layers to the canvas (canvas units, y down) at scale `k`.
func render(_ name: String, k: CGFloat, _ build: (CALayer) -> Void) {
    CATransaction.begin()
    CATransaction.setDisableActions(true)
    let root = CALayer()
    root.frame = CGRect(x: 0, y: 0, width: side, height: side)
    let canvas = group()
    root.addSublayer(canvas)
    canvas.position = CGPoint(x: 0, y: side)
    canvas.transform = CATransform3DMakeScale(k, -k, 1)
    build(canvas)
    setContentsScale(canvas, 2 * k)
    CATransaction.commit()
    let px = Int(side * 2)
    let ctx = CGContext(data: nil, width: px, height: px, bitsPerComponent: 8, bytesPerRow: 0,
                        space: CGColorSpace(name: CGColorSpace.sRGB)!,
                        bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    ctx.scaleBy(x: 2, y: 2)
    root.render(in: ctx)
    writePNG(ctx.makeImage()!, to: out.appendingPathComponent("\(name).png"))
    print("wrote cg/\(name).png")
}

let fur = rgb(0xE8A04C), ink = rgb(0x2B2118)

render("ellipse", k: 1.2) { c in
    c.addSublayer(shape(ellipse(CGPoint(x: 13.3, y: 12.1), 9.6, 6.7), fill: fur, stroke: ink, width: 0.9))
}

render("rounded_rect", k: 1.2) { c in
    c.addSublayer(shape(CGPath(roundedRect: CGRect(x: 2.7, y: 3.4, width: 20.6, height: 14.3), cornerWidth: 5.5, cornerHeight: 3.1,
                               transform: nil),
                        fill: rgb(0x3A3F4A), stroke: rgb(0x9AA3B5), width: 0.6))
    let cap = CGMutablePath()
    cap.addRoundedRect(in: CGRect(x: 5.2, y: 19.1, width: 9.3, height: 5.8), cornerWidth: 1.7, cornerHeight: 1.5)
    c.addSublayer(shape(cap, fill: rgb(0xD8DCE3), stroke: rgb(0x6B7280), width: 0.35))
}

// Ellipse, rounded rect, rect and a full counter-clockwise arc in one non-zero path: a hole
// anywhere means two of them wind oppositely.
func directionMix() -> CGPath {
    let p = CGMutablePath()
    p.addEllipse(in: CGRect(x: 3.1, y: 3.3, width: 16.4, height: 12.2))
    p.addRoundedRect(in: CGRect(x: 10.2, y: 8.4, width: 14.5, height: 13.1), cornerWidth: 3.0, cornerHeight: 2.2)
    p.addRect(CGRect(x: 15.3, y: 1.6, width: 8.2, height: 9.4))
    p.addArc(center: CGPoint(x: 8.1, y: 19.2), radius: 5.3, startAngle: 0, endAngle: 2 * .pi, clockwise: false)
    return p
}

render("direction_mix", k: 1.2) { c in
    c.addSublayer(shape(directionMix(), fill: rgb(0x3A6EA5)))
}

render("union_ellipses", k: 1.2) { c in
    let p = CGMutablePath()
    p.addEllipse(in: CGRect(x: 3.2, y: 4.1, width: 13.6, height: 11.8))
    p.addEllipse(in: CGRect(x: 9.7, y: 8.3, width: 14.1, height: 15.2))
    c.addSublayer(shape(p, fill: rgb(0x5A8F3C, 0.7)))
}

render("arct_mouth", k: 1.2) { c in
    c.addSublayer(shape(mouth(0.8, cx: 13.1, top: 2.3), fill: rgb(0x5B2A2E)))
    c.addSublayer(shape(mouth(0.3, cx: 13.4, top: 18.6), fill: rgb(0x5B2A2E), stroke: ink, width: 0.5))
}

render("arc_scaled", k: 1.2) { c in
    c.addSublayer(shape(CGPath(ellipseIn: bowlRim, transform: nil), fill: rgb(0x7A4E2D)))
    let rim = shape(rimArc(bowlRim), stroke: rgb(0xFFFFFF, 0.85), width: 0.55)
    c.addSublayer(rim)
    c.addSublayer(shape(longArc(), stroke: ink, width: 0.8))
}

render("stroke_thin", k: 0.7) { c in
    c.addSublayer(shape(ellipse(CGPoint(x: 12.3, y: 12.6), 8.1, 7.7), stroke: ink, width: 0.3))
    let line = CGMutablePath()
    line.move(to: CGPoint(x: 3.2, y: 30.4))
    line.addLine(to: CGPoint(x: 40.6, y: 22.3))
    c.addSublayer(shape(line, stroke: ink, width: 0.25))
    let quad = CGMutablePath()
    quad.move(to: CGPoint(x: 4.6, y: 41.2))
    quad.addQuadCurve(to: CGPoint(x: 40.3, y: 39.6), control: CGPoint(x: 22.4, y: 27.9))
    c.addSublayer(shape(quad, stroke: ink, width: 0.3))
    let zig = CGMutablePath()
    zig.addLines(between: [CGPoint(x: 25.1, y: 3.3), CGPoint(x: 29.4, y: 14.2), CGPoint(x: 33.6, y: 4.1), CGPoint(x: 38.2, y: 15.7),
                           CGPoint(x: 42.5, y: 5.0)])
    c.addSublayer(shape(zig, stroke: ink, width: 0.25))
}

render("dash", k: 1.2) { c in
    let rocket = CGMutablePath()
    rocket.move(to: CGPoint(x: 3.1, y: 19.6))
    rocket.addQuadCurve(to: CGPoint(x: 24.2, y: 4.3), control: CGPoint(x: 6.2, y: 4.1))
    let r = shape(rocket, stroke: rgb(0xD98A1F), width: 0.5)
    r.lineDashPattern = [0.6, 0.9]
    c.addSublayer(r)
    let twist = CGMutablePath()
    twist.move(to: CGPoint(x: 2.9, y: 24.3))
    twist.addLine(to: CGPoint(x: 24.1, y: 23.6))
    let t = shape(twist, stroke: rgb(0x8A6D3B), width: 0.3)
    t.lineDashPattern = [0.5, 0.7]
    c.addSublayer(t)
}

render("gradient_diagonal", k: 0.16) { c in
    c.addSublayer(gradient(frame: CGRect(origin: .zero, size: canvasSize), start: CGPoint(x: 0.15, y: 0), end: CGPoint(x: 0.85, y: 1),
                           colors: [rgb(0xF2C14E), rgb(0x3A6EA5), rgb(0xE0607E)], locations: nil))
}

render("gradient_alpha4", k: 1.2) { c in
    c.addSublayer(shape(CGPath(rect: CGRect(x: 2, y: 2, width: 11, height: 22), transform: nil), fill: rgb(0xC98A4B)))
    c.addSublayer(gradient(frame: CGRect(x: 3.5, y: 2.5, width: 19, height: 21), start: CGPoint(x: 0.5, y: 0), end: CGPoint(x: 0.5, y: 1),
                           colors: [rgb(0xFFFFFF, 0.22), rgb(0xFFFFFF, 0), rgb(0x000000, 0), rgb(0x2A1A10, 0.42)],
                           locations: [0, 0.4, 0.6, 1]))
}

// The rim light's construction: a canvas-size gradient masked by a group of stroked paths, one
// of them under its own transform.
render("mask_stroked", k: 1.2) { c in
    let g = gradient(frame: CGRect(origin: .zero, size: canvasSize), start: CGPoint(x: 0.15, y: 0), end: CGPoint(x: 0.85, y: 1),
                     colors: [rgb(0xF2C14E), rgb(0x3A6EA5)], locations: nil)
    let mask = group()
    mask.addSublayer(shape(ellipse(CGPoint(x: 13, y: 12), 9, 7), stroke: rgb(0x000000), width: 2.6))
    let turned = group()
    turned.transform = rotation(0.3, about: CGPoint(x: 13, y: 12))
    let line = CGMutablePath()
    line.addLines(between: [CGPoint(x: 4, y: 22), CGPoint(x: 10, y: 25), CGPoint(x: 18, y: 23), CGPoint(x: 23, y: 18)])
    turned.addSublayer(shape(line, stroke: rgb(0x000000), width: 2.6))
    mask.addSublayer(turned)
    g.mask = mask
    c.addSublayer(g)
}

// An eye inside the ducking cut: the iris-masked content inside the masked `upper` group.
render("mask_nested", k: 1.2) { c in
    let upper = group()
    let cut = shape(CGPath(rect: CGRect(x: -10, y: -200, width: 220, height: 216.5), transform: nil), fill: rgb(0x000000))
    upper.mask = cut
    upper.addSublayer(shape(ellipse(CGPoint(x: 13, y: 13), 12, 11), fill: fur))
    let content = group()
    content.mask = shape(ellipse(CGPoint(x: 13, y: 12), 6.2, 6.4), fill: rgb(0x000000))
    content.addSublayer(shape(ellipse(CGPoint(x: 13, y: 12), 6.2, 6.4), fill: rgb(0xF2C14E)))
    content.addSublayer(shape(ellipse(CGPoint(x: 13.5, y: 12.4), 2.2, 4.6), fill: rgb(0x1A1A1A)))
    content.addSublayer(shape(CGPath(rect: CGRect(x: 5, y: 3, width: 16, height: 6.5), transform: nil), fill: fur))
    let edge = CGMutablePath()
    edge.move(to: CGPoint(x: 6, y: 9.5))
    edge.addLine(to: CGPoint(x: 20, y: 9.5))
    content.addSublayer(shape(edge, stroke: rgb(0x3B2A1E), width: 0.9))
    upper.addSublayer(content)
    c.addSublayer(upper)
}

// §8.6: a half-opaque group of two overlapping shapes, and a half-opaque fill + stroke layer.
render("group_opacity", k: 1.2) { c in
    let g = group()
    g.opacity = 0.5
    g.addSublayer(shape(ellipse(CGPoint(x: 8.5, y: 8.7), 6, 6), fill: rgb(0xD9473B)))
    g.addSublayer(shape(ellipse(CGPoint(x: 14.6, y: 9.1), 6, 6), fill: rgb(0x3A6EA5)))
    c.addSublayer(g)
    let s = shape(ellipse(CGPoint(x: 13.2, y: 19.8), 9, 4.2), fill: rgb(0xF2C14E), stroke: rgb(0x1A1A1A), width: 1.6)
    s.opacity = 0.5
    c.addSublayer(s)
}

// §8.7: the first sibling has the larger zPosition (as a lower paw does).
render("zposition", k: 1.2) { c in
    let p = group()
    p.zPosition = 120
    p.addSublayer(shape(CGPath(rect: CGRect(x: 3, y: 3, width: 14, height: 14), transform: nil), fill: rgb(0xD9473B)))
    let q = group()
    q.zPosition = 100
    q.addSublayer(shape(CGPath(rect: CGRect(x: 10, y: 10, width: 14, height: 14), transform: nil), fill: rgb(0x3A6EA5)))
    c.addSublayer(p)
    c.addSublayer(q)
}

render("transform_concat", k: 1.2) { c in
    let g1 = group()
    g1.transform = rotation(0.5, about: CGPoint(x: 13, y: 13))
    let g2 = group()
    g2.transform = CATransform3DConcat(scale(1.3, 0.7, about: CGPoint(x: 12, y: 12)), CATransform3DMakeTranslation(2, -1.5, 0))
    let arrow = CGMutablePath()
    arrow.addLines(between: [CGPoint(x: 6, y: 8), CGPoint(x: 18, y: 8), CGPoint(x: 18, y: 5), CGPoint(x: 23, y: 11),
                             CGPoint(x: 18, y: 17), CGPoint(x: 18, y: 14), CGPoint(x: 6, y: 14)])
    arrow.closeSubpath()
    g2.addSublayer(shape(arrow, fill: rgb(0x5A8F3C), stroke: rgb(0x1A1A1A), width: 0.6))
    g1.addSublayer(g2)
    g1.addSublayer(shape(ellipse(CGPoint(x: 7, y: 20), 3, 2), fill: rgb(0xD9473B)))
    c.addSublayer(g1)
}

// The head as the app draws it (fur fill, 0.9 chin line), around the right tuft and the left one.
render("union_head", k: 1.2) { c in
    let g = group()
    g.transform = CATransform3DMakeTranslation(-112, -55, 0)
    g.addSublayer(shape(headPath(), fill: fur, stroke: ink, width: 0.9))
    c.addSublayer(g)
}

render("union_head_left", k: 0.7) { c in
    let g = group()
    g.transform = CATransform3DMakeTranslation(-60, -50, 0)
    g.addSublayer(shape(headPath(), fill: fur, stroke: ink, width: 0.9))
    c.addSublayer(g)
}

// A raised paw: `limb.union(mitten)` filled and stroked (the mitten is itself a union, with
// overlapping toes).
render("union_mitten", k: 1.2) { c in
    let edge = limb().union(mitten())
    c.addSublayer(shape(edge, fill: fur, stroke: ink, width: 1.0))
}

// `CGColor(gray:alpha:)` (generic gray, γ 2.2) as an sRGB bitmap stores it.
render("gray_swatch", k: 1.0) { c in
    c.addSublayer(shape(CGPath(rect: CGRect(x: 0, y: 0, width: 16, height: 32), transform: nil), fill: CGColor(gray: 0.5, alpha: 1)))
    c.addSublayer(shape(CGPath(rect: CGRect(x: 16, y: 0, width: 16, height: 32), transform: nil), fill: CGColor(gray: 0.95, alpha: 1)))
}

// MARK: - Path elements

var dump = "# CGPath elements, dumped by cg_refs.swift. Each case: `= name`, then M/L/Q/C/Z lines.\n"
dump += "# allowsGroupOpacity default: \(CALayer().allowsGroupOpacity)\n"

func f(_ v: CGFloat) -> String { String(format: "%.17g", Double(v)) }

func record(_ name: String, _ path: CGPath) {
    dump += "= \(name)\n"
    path.applyWithBlock { e in
        let p = e.pointee.points
        switch e.pointee.type {
        case .moveToPoint: dump += "M \(f(p[0].x)) \(f(p[0].y))\n"
        case .addLineToPoint: dump += "L \(f(p[0].x)) \(f(p[0].y))\n"
        case .addQuadCurveToPoint: dump += "Q \(f(p[0].x)) \(f(p[0].y)) \(f(p[1].x)) \(f(p[1].y))\n"
        case .addCurveToPoint:
            dump += "C \(f(p[0].x)) \(f(p[0].y)) \(f(p[1].x)) \(f(p[1].y)) \(f(p[2].x)) \(f(p[2].y))\n"
        case .closeSubpath: dump += "Z\n"
        @unknown default: dump += "?\n"
        }
    }
}

record("ellipse_in", CGPath(ellipseIn: CGRect(x: 3.1, y: 4.2, width: 20.6, height: 14.3), transform: nil))
do {
    let p = CGMutablePath()
    p.addEllipse(in: CGRect(x: 3.1, y: 4.2, width: 20.6, height: 14.3))
    record("add_ellipse", p)
}
do {
    var t = CGAffineTransform(translationX: 13, y: 12).rotated(by: 0.4)
    record("ellipse_in_transformed", CGPath(ellipseIn: CGRect(x: -7, y: -6, width: 14, height: 12), transform: &t))
}
record("rounded_rect", CGPath(roundedRect: CGRect(x: 2.7, y: 3.4, width: 20.6, height: 14.3), cornerWidth: 5.5, cornerHeight: 3.1,
                              transform: nil))
do {
    let p = CGMutablePath()
    p.addRoundedRect(in: CGRect(x: 5.2, y: 19.1, width: 9.3, height: 5.8), cornerWidth: 1.7, cornerHeight: 1.5)
    record("add_rounded_rect", p)
}
record("rect", CGPath(rect: CGRect(x: 15.3, y: 1.6, width: 8.2, height: 9.4), transform: nil))
do {
    let p = CGMutablePath()
    p.addArc(center: CGPoint(x: 8.1, y: 19.2), radius: 5.3, startAngle: 0, endAngle: 2 * .pi, clockwise: false)
    record("arc_full", p)
}
do {
    let p = CGMutablePath()
    p.addArc(center: CGPoint(x: 10, y: 10), radius: 5, startAngle: 0.3, endAngle: 2.9, clockwise: false)
    record("arc_ccw", p)
}
do {
    let p = CGMutablePath()
    p.addArc(center: CGPoint(x: 10, y: 10), radius: 5, startAngle: 0.3, endAngle: 2.9, clockwise: true)
    record("arc_cw", p)
}
do {
    let p = CGMutablePath()
    p.move(to: CGPoint(x: 1, y: 2))
    p.addArc(center: CGPoint(x: 10, y: 10), radius: 4, startAngle: 4.0, endAngle: 0.5, clockwise: false)
    record("arc_after_move", p)
}
// How CG normalizes a sweep: past a full turn, none, and the wrong way round.
for (name, start, end, cw) in [("arc_over_ccw", 0.0, 7.0, false), ("arc_over_cw", 0.5, 7.5, true),
                               ("arc_under_ccw", 0.5, -7.0, false), ("arc_under_cw", 0.0, -7.0, true),
                               ("arc_zero", 1.0, 1.0, false), ("arc_half", 0.0, Double.pi, false)] as [(String, Double, Double, Bool)] {
    let p = CGMutablePath()
    p.addArc(center: CGPoint(x: 10, y: 10), radius: 5, startAngle: start, endAngle: end, clockwise: cw)
    record(name, p)
}
record("arc_long_cw", longArc())
record("direction_mix", directionMix())
record("arc_scaled", rimArc(bowlRim))
record("arct_mouth_08", mouth(0.8, cx: 13.1, top: 2.3))
record("arct_mouth_03", mouth(0.3, cx: 13.4, top: 18.6))
record("head_union", headPath())
record("mitten_union", limb().union(mitten()))

try dump.write(to: out.appendingPathComponent("paths.txt"), atomically: true, encoding: .utf8)
print("wrote cg/paths.txt")

// MARK: - Generic gray

// What a `CGColor(gray:alpha:)` fill stores in an sRGB bitmap, across the range (toe included).
var grays = "# CGColor(gray: v, alpha: 1) filled into an sRGB 8-bit bitmap: v, then the stored level.\n"
for v in [0.01, 0.02, 0.03, 0.04] + (0...20).map({ Double($0) / 20 }) {
    let ctx = CGContext(data: nil, width: 1, height: 1, bitsPerComponent: 8, bytesPerRow: 0,
                        space: CGColorSpace(name: CGColorSpace.sRGB)!,
                        bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    ctx.setFillColor(CGColor(gray: v, alpha: 1))
    ctx.fill(CGRect(x: 0, y: 0, width: 1, height: 1))
    grays += "\(v) \(ctx.data!.assumingMemoryBound(to: UInt8.self)[0])\n"
}
try grays.write(to: out.appendingPathComponent("gray.txt"), atomically: true, encoding: .utf8)
print("wrote cg/gray.txt")

// MARK: - Gradient colors

// What a two-color `CAGradientLayer` (64 × 1 pt, scale 1, left to right) stores at every third
// pixel: CA blends in Generic RGB, and clips saturated colors to its gamut.
var gradients = "# CAGradientLayer, 64 x 1 px, start (0, 0.5), end (1, 0.5): from, to, their alphas, x, stored premultiplied RGBA.\n"
for (from, to) in [(0xF2C14E, 0x3A6EA5), (0xD9473B, 0x2EA043), (0xFF0000, 0x00FF00), (0xFFFFFF, 0x2B2118)] as [(UInt32, UInt32)] {
    for alphas in [(1.0, 1.0), (0.22, 0.42)] as [(CGFloat, CGFloat)] {
        let g = CAGradientLayer()
        g.frame = CGRect(x: 0, y: 0, width: 64, height: 1)
        g.startPoint = CGPoint(x: 0, y: 0.5)
        g.endPoint = CGPoint(x: 1, y: 0.5)
        g.colors = [rgb(from, alphas.0), rgb(to, alphas.1)]
        let ctx = CGContext(data: nil, width: 64, height: 1, bitsPerComponent: 8, bytesPerRow: 0,
                            space: CGColorSpace(name: CGColorSpace.sRGB)!,
                            bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
        g.render(in: ctx)
        let b = ctx.data!.assumingMemoryBound(to: UInt8.self)
        for x in stride(from: 0, to: 64, by: 3) {
            gradients += String(format: "%06X %06X %.2f %.2f %d %d %d %d %d\n", from, to, alphas.0, alphas.1, x,
                                b[x * 4], b[x * 4 + 1], b[x * 4 + 2], b[x * 4 + 3])
        }
    }
}
try gradients.write(to: out.appendingPathComponent("gradient.txt"), atomically: true, encoding: .utf8)
print("wrote cg/gradient.txt")
