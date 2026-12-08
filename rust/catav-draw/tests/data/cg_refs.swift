// The Core Graphics oracle for `catav-draw`'s rasterizer (tests/primitives.rs, shadows.rs, text.rs).
//
// Renders each primitive case the way the reference raster renders the cat: a layer tree in canvas
// units (every part layer canvas-sized and anchored at the origin, as `LayerKit` builds them) under
// a `scale(k, −k)` canvas, drawn with `CALayer.render(in:)` into an sRGB, 8-bit, premultiplied
// bitmap at scale 2. Each primitive case is 32 × 32 pt, so 64 × 64 px. Also dumps the elements of
// the `CGPath`s that `catav_draw::path` reproduces, into `cg/paths.txt`. The shadow cases
// (tests/shadows.rs) go to `cg/shadow/`; the text labels (tests/text.rs) to `cg/text/`, with
// CoreText's metrics in `cg/text_metrics.txt`.
//
// Run from anywhere with `swift <this file>` (rust/catav-draw/tests/data/cg_refs.swift from the
// repository root). Writes next to itself. Stand-alone on purpose: it doesn't import the app's
// code, and the app is never touched.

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

/// The food bowl's rim highlight (the routines' drawing): a unit arc under a non-uniform scale.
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

/// Renders one case: `build` adds layers to the canvas (canvas units, y down) at scale `k`, into
/// a `width` × `height` pt image (2 px per point) under `dir`.
func render(_ name: String, k: CGFloat, width: CGFloat = side, height: CGFloat = side, dir: String = "",
            _ build: (CALayer) -> Void) {
    CATransaction.begin()
    CATransaction.setDisableActions(true)
    let root = CALayer()
    root.frame = CGRect(x: 0, y: 0, width: width, height: height)
    let canvas = group()
    root.addSublayer(canvas)
    canvas.position = CGPoint(x: 0, y: height)
    canvas.transform = CATransform3DMakeScale(k, -k, 1)
    build(canvas)
    setContentsScale(canvas, 2 * k)
    CATransaction.commit()
    let ctx = CGContext(data: nil, width: Int(width * 2), height: Int(height * 2), bitsPerComponent: 8, bytesPerRow: 0,
                        space: CGColorSpace(name: CGColorSpace.sRGB)!,
                        bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    ctx.scaleBy(x: 2, y: 2)
    root.render(in: ctx)
    let folder = dir.isEmpty ? out : out.appendingPathComponent(dir)
    try! FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    writePNG(ctx.makeImage()!, to: folder.appendingPathComponent("\(name).png"))
    print("wrote cg/\(dir.isEmpty ? "" : dir + "/")\(name).png")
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

// Strokes at most 1 device pixel wide: short segments at widths around the switch (caps), the
// sparkler's crossed stars, segments drawn over each other (two subpaths, there and back, a
// six-armed snowflake), and confetti streamers' tight S (2 px wide).
func hairlines(_ c: CALayer) {
    for (j, w) in [0.2, 0.3, 0.4, 0.5, 0.7, 0.9].enumerated() as EnumeratedSequence<[CGFloat]> {
        let p = CGMutablePath()
        for i in 0..<4 {
            let x = 3 + CGFloat(i) * 6.3 + CGFloat(i) * 0.137, y = 3 + CGFloat(j) * 4.3 + CGFloat(i) * 0.093
            p.move(to: CGPoint(x: x - 0.8, y: y)); p.addLine(to: CGPoint(x: x + 0.8, y: y))
            let x2 = 30 + CGFloat(i) * 6.3 + CGFloat(i) * 0.137
            p.move(to: CGPoint(x: x2, y: y - 0.8)); p.addLine(to: CGPoint(x: x2, y: y + 0.8))
        }
        c.addSublayer(shape(p, stroke: rgb(0xFFE7A0), width: w))
    }
    let stars = CGMutablePath()
    for i in 0..<8 {
        let x = 4 + CGFloat(i) * 6.1 + CGFloat(i) * 0.137, y = 29 + CGFloat(i) * 0.093
        stars.move(to: CGPoint(x: x - 0.8, y: y)); stars.addLine(to: CGPoint(x: x + 0.8, y: y))
        stars.move(to: CGPoint(x: x, y: y - 0.8)); stars.addLine(to: CGPoint(x: x, y: y + 0.8))
    }
    c.addSublayer(shape(stars, stroke: rgb(0xFFE7A0), width: 0.3))
    let twice = CGMutablePath()
    twice.move(to: CGPoint(x: 2, y: 34.3)); twice.addLine(to: CGPoint(x: 20, y: 34.3))
    twice.move(to: CGPoint(x: 2, y: 34.3)); twice.addLine(to: CGPoint(x: 20, y: 34.3))
    twice.move(to: CGPoint(x: 2, y: 37.3)); twice.addLine(to: CGPoint(x: 20, y: 37.3)); twice.addLine(to: CGPoint(x: 2, y: 37.3))
    for k in 0..<3 {
        let a = CGFloat(k) * .pi / 3 + .pi / 2
        twice.move(to: CGPoint(x: 30 - cos(a) * 3, y: 36 - sin(a) * 3)); twice.addLine(to: CGPoint(x: 30 + cos(a) * 3, y: 36 + sin(a) * 3))
    }
    c.addSublayer(shape(twice, stroke: rgb(0x1D7A3D), width: 0.3))
    let streamers = CGMutablePath()
    for i in 0..<5 {
        let w = CGMutablePath()
        w.move(to: .zero)
        w.addCurve(to: CGPoint(x: 0, y: 7.5), control1: CGPoint(x: 2.2, y: 1.8), control2: CGPoint(x: -2.2, y: 5.4))
        let tr = CGAffineTransform(translationX: 5 + CGFloat(i) * 10.3, y: 41.1 + CGFloat(i) * 0.21).rotated(by: CGFloat(i) * 0.7 - 0.2)
        streamers.addPath(w, transform: tr)
    }
    c.addSublayer(shape(streamers, stroke: rgb(0x2DC2B3), width: 0.8))
}

render("stroke_hairline_small", k: 0.7, width: 64, height: 48, hairlines)
render("stroke_hairline_large", k: 1.2, width: 64, height: 48, hairlines)

// Thin strokes building up: where a later segment ends in a pixel its coverage adds to what is
// there, where it runs through it doesn't (the tea mug's snowflake, T-junctions both ways round, a
// crossing); curves drawn in two halves that overlap at the split (a tight quarter arc, a long arc,
// keycap and rounded-rect corners); a path that is one straight segment along a pixel row or
// column, drawn at its true width with square caps.
func thinProps(_ c: CALayer) {
    let flake = CGMutablePath(), fc = CGPoint(x: 6.3, y: 6.7)
    for k in 0..<6 {
        let a = CGFloat(k) * .pi / 3 + .pi / 2
        flake.move(to: fc); flake.addLine(to: CGPoint(x: fc.x + cos(a) * 1.8, y: fc.y + sin(a) * 1.8))
        let mid = CGPoint(x: fc.x + cos(a) * 1.15, y: fc.y + sin(a) * 1.15)
        for side in [-1.0, 1.0] {
            let b = a + CGFloat(side) * 0.75
            flake.move(to: mid); flake.addLine(to: CGPoint(x: mid.x + cos(b) * 0.65, y: mid.y + sin(b) * 0.65))
        }
    }
    c.addSublayer(shape(flake, stroke: rgb(0xFFF8EE), width: 0.55))
    for (i, verticalFirst) in [true, false].enumerated() {
        let x = 16.3 + CGFloat(i) * 10, p = CGMutablePath()
        let v = { p.move(to: CGPoint(x: x, y: 3.3)); p.addLine(to: CGPoint(x: x, y: 11.3)) }
        let h = { p.move(to: CGPoint(x: x, y: 7.3)); p.addLine(to: CGPoint(x: x + 5, y: 7.3)) }
        if verticalFirst { v(); h() } else { h(); v() }
        c.addSublayer(shape(p, stroke: rgb(0xFFFFFF), width: 0.55))
    }
    let cross = CGMutablePath()
    cross.move(to: CGPoint(x: 38.3, y: 3.3)); cross.addLine(to: CGPoint(x: 38.3, y: 11.3))
    cross.move(to: CGPoint(x: 35.3, y: 7.3)); cross.addLine(to: CGPoint(x: 41.3, y: 7.3))
    c.addSublayer(shape(cross, stroke: rgb(0xFFFFFF), width: 0.55))
    let arc = CGMutablePath()
    arc.addArc(center: CGPoint(x: 45.3, y: 4.3), radius: 1.2, startAngle: 0, endAngle: .pi / 2, clockwise: false)
    c.addSublayer(shape(arc, stroke: rgb(0xFFFFFF), width: 0.55))
    let long = CGMutablePath()
    long.addArc(center: CGPoint(x: 2.3, y: 14.3), radius: 14, startAngle: 0.15, endAngle: 1.35, clockwise: false)
    c.addSublayer(shape(long, stroke: rgb(0xFFFFFF), width: 0.55))
    let key = CGMutablePath()
    key.addRoundedRect(in: CGRect(x: 20.25, y: 15.15, width: 9.3, height: 5.8), cornerWidth: 1.7, cornerHeight: 1.5)
    c.addSublayer(shape(key, stroke: rgb(0xD8DCE3), width: 0.35))
    let rr = CGMutablePath()
    rr.addRoundedRect(in: CGRect(x: 32.3, y: 14.2, width: 14, height: 7), cornerWidth: 3, cornerHeight: 3)
    c.addSublayer(shape(rr, stroke: rgb(0xFFFFFF), width: 0.6))
    let vertical = CGMutablePath()
    vertical.move(to: CGPoint(x: 48.3, y: 14.3)); vertical.addLine(to: CGPoint(x: 48.3, y: 22.3))
    c.addSublayer(shape(vertical, stroke: rgb(0xFFFFFF), width: 0.55))
    let horizontal = CGMutablePath()
    horizontal.move(to: CGPoint(x: 20.3, y: 25.3)); horizontal.addLine(to: CGPoint(x: 30.3, y: 25.3))
    c.addSublayer(shape(horizontal, stroke: rgb(0xFFFFFF, 0.95), width: 0.25))
}

render("stroke_thin_props_small", k: 0.7, width: 64, height: 48, thinProps)
render("stroke_thin_props_large", k: 1.2, width: 64, height: 48, thinProps)

// Long polylines: a path that is one open run of 256 or more straight segments is stroked 127
// segments at a time, each run with its own caps and its own dash pattern, and composited on its
// own, so a translucent line is darker where two runs meet (the garland's shadow at points 127 and
// 254), and a dash starts afresh there; a closing line is the last run's. A path with a curve or a
// second subpath is stroked whole.
func longPolylines(_ c: CALayer) {
    func wave(_ n: Int, y: CGFloat, from x0: CGFloat = 2.2, to x1: CGFloat = 51.2) -> [CGPoint] {
        (0..<n).map { i in
            CGPoint(x: x0 + CGFloat(i) * (x1 - x0) / CGFloat(n - 1), y: y + 1.6 * sin(CGFloat(i) * 0.05))
        }
    }
    let runs = CGMutablePath()
    runs.addLines(between: wave(300, y: 5.3))
    c.addSublayer(shape(runs, stroke: rgb(0x000000, 0.4), width: 1.6))
    let dashedRuns = CGMutablePath()
    dashedRuns.addLines(between: wave(260, y: 12.4))
    let dashed = shape(dashedRuns, stroke: rgb(0x1D7A3D, 0.7), width: 0.3)
    dashed.lineDashPattern = [0.9, 0.6]
    c.addSublayer(dashed)
    let two = CGMutablePath()
    two.addLines(between: wave(151, y: 19.3, to: 25.8))
    two.addLines(between: wave(151, y: 19.3, from: 27.4))
    c.addSublayer(shape(two, stroke: rgb(0x000000, 0.4), width: 1.6))
    let closed = CGMutablePath()
    closed.addLines(between: wave(300, y: 26.3))
    closed.closeSubpath()
    c.addSublayer(shape(closed, stroke: rgb(0x000000, 0.4), width: 1.6))
    let curved = CGMutablePath()
    curved.addLines(between: wave(280, y: 33.3))
    curved.addQuadCurve(to: CGPoint(x: 52.6, y: 33.6), control: CGPoint(x: 52.2, y: 34.4))
    c.addSublayer(shape(curved, stroke: rgb(0x000000, 0.4), width: 1.6))
    // 255 segments are stroked whole, 256 in runs.
    for (j, n) in [256, 257].enumerated() {
        let p = CGMutablePath()
        p.addLines(between: wave(n, y: 40.3 + 7 * CGFloat(j)))
        c.addSublayer(shape(p, stroke: rgb(0x000000, 0.4), width: 1.6))
    }
}

render("stroke_long_polylines", k: 1.2, width: 64, height: 64, longPolylines)

// Thin strokes under a non-uniform scale: Core Graphics draws a stroke at most 1 device pixel wide
// as its thin lines only when the transform scales x and y alike (rotated or not); under any other
// it strokes the true outline, round caps and all, so where lines cross they cover more (the
// holiday scarf's flakes, scaled with the cat's breath at 180 pt). Each row: the scarf's tail flake
// (r 1.05, 0.28 wide) at five sub-pixel spots, under the scarf's scale; the same scaled alike (thin
// lines); its small cream flakes (r 0.8); knit stitches, a dashed line and an arc under the scarf's
// scale.
func thinNonUniform(_ c: CALayer) {
    func flake(_ p: CGPoint, _ r: CGFloat) -> CGPath {
        let f = CGMutablePath()
        for k in 0..<3 {
            let a = CGFloat(k) * .pi / 3 + .pi / 2
            f.move(to: CGPoint(x: p.x - cos(a) * r, y: p.y - sin(a) * r))
            f.addLine(to: CGPoint(x: p.x + cos(a) * r, y: p.y + sin(a) * r))
        }
        return f
    }
    let green = rgb(0x1D7A3D), cream = rgb(0xFFF4E0, 0.95)
    for i in 0..<5 {
        let x = 4.3 + CGFloat(i) * 6.9 + CGFloat(i) * 0.137
        for (j, (sx, sy, r, color)) in [(1.0089, 1.0163, 1.05, green), (1.0126, 1.0126, 1.05, green),
                                        (1.0089, 1.0163, 0.8, cream)].enumerated() as EnumeratedSequence<[(CGFloat, CGFloat, CGFloat, CGColor)]> {
            let p = CGPoint(x: x, y: 3.6 + CGFloat(j) * 4.4 + CGFloat(i) * 0.093)
            let l = shape(flake(p, r), stroke: color, width: 0.28)
            l.transform = scale(sx, sy, about: p)
            c.addSublayer(l)
        }
    }
    let about = CGPoint(x: 20, y: 20)
    let knit = CGMutablePath()
    var t: CGFloat = 2.3
    while t < 30 {
        knit.move(to: CGPoint(x: t - 0.55, y: 16.6)); knit.addLine(to: CGPoint(x: t, y: 17.45))
        knit.addLine(to: CGPoint(x: t + 0.55, y: 16.6))
        t += 1.43
    }
    let knitLayer = shape(knit, stroke: rgb(0x8E1F2B, 0.55), width: 0.35)
    knitLayer.transform = scale(1.0089, 1.0163, about: about)
    c.addSublayer(knitLayer)
    let dash = CGMutablePath()
    dash.move(to: CGPoint(x: 2.4, y: 20.3)); dash.addLine(to: CGPoint(x: 30.1, y: 21.6))
    let dashLayer = shape(dash, stroke: rgb(0x3F6B4A), width: 0.3)
    dashLayer.lineDashPattern = [0.5, 0.7]
    dashLayer.transform = scale(1.0089, 1.0163, about: about)
    c.addSublayer(dashLayer)
    let arc = CGMutablePath()
    arc.addArc(center: CGPoint(x: 15.3, y: 28.4), radius: 5.5, startAngle: 0.2, endAngle: 2.9, clockwise: false)
    let arcLayer = shape(arc, stroke: rgb(0xFFFFFF), width: 0.4)
    arcLayer.transform = scale(1.0089, 1.0163, about: about)
    c.addSublayer(arcLayer)
}

render("stroke_thin_nonuniform", k: 0.9, width: 32, height: 32, thinNonUniform)

// Wide strokes' edges: the headphones' band (5 and 3.6 wide, 9 and 6.5 px at 180 pt) at the
// reference raster's sub-pixel spot at 180 pt (moved by whole pixels, and up by its 0.6-px crop),
// and the confetti's streamers (0.8 wide, 2.6 px at 320 pt). Their edges run nearly along the pixel
// rows and columns for many pixels, where a quarter-pixel grid's error shows.
func wideEdges(_ c: CALayer) {
    let band = CGMutablePath()
    band.move(to: CGPoint(x: 68.5, y: 54))
    band.addCurve(to: CGPoint(x: 131.5, y: 54), control1: CGPoint(x: 66, y: 22), control2: CGPoint(x: 134, y: 22))
    var shift = CGAffineTransform(translationX: -60, y: -20 - 1.0 / 3)
    let moved = band.copy(using: &shift)!
    c.addSublayer(shape(moved, stroke: rgb(0xE9D85A), width: 5))
    c.addSublayer(shape(moved, stroke: rgb(0x2C2C2E), width: 3.6))
    let streamers = CGMutablePath()
    for i in 0..<4 {
        let w = CGMutablePath()
        w.move(to: .zero)
        w.addCurve(to: CGPoint(x: 0, y: 7.5), control1: CGPoint(x: 2.2, y: 1.8), control2: CGPoint(x: -2.2, y: 5.4))
        let tr = CGAffineTransform(translationX: 12 + CGFloat(i) * 6, y: 20.6 + CGFloat(i) * 0.21).rotated(by: CGFloat(i) * 0.7 - 0.2)
        streamers.addPath(w, transform: tr)
    }
    let layer = shape(streamers, stroke: rgb(0xFFFFFF), width: 0.8)
    layer.transform = CATransform3DMakeScale(16.0 / 9, 16.0 / 9, 1)
    c.addSublayer(layer)
}

render("stroke_wide_edges", k: 0.9, width: 80, height: 48, wideEdges)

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

// MARK: - Shadows (tests/shadows.rs), into cg/shadow/

func shadowed(_ l: CALayer, color: CGColor, opacity: Float, radius: CGFloat, offset: CGSize = .zero, path: CGPath? = nil) {
    l.shadowColor = color
    l.shadowOpacity = opacity
    l.shadowRadius = radius
    l.shadowOffset = offset
    l.shadowPath = path
}

/// Every radius the app uses (underglow 1.4, contact 1.5, pop-up and bolt 2, keycaps 2.2, Caps
/// Lock light 2.4, eye glow 3.2, ambient 6), at Small and Large.
let shadowRadii: [CGFloat] = [1.4, 1.5, 2.0, 2.2, 2.4, 3.2, 6]
let shadowScales: [CGFloat] = [0.7, 1.2]
let shadowSide: CGFloat = 40   // points; 80 px

/// `ChargingBolt`'s outline, with its top at `o`.
func bolt(_ o: CGPoint) -> CGPath {
    let p = CGMutablePath()
    p.move(to: CGPoint(x: o.x + 1.6, y: o.y))
    p.addLine(to: CGPoint(x: o.x - 1.8, y: o.y + 4.6))
    p.addLine(to: CGPoint(x: o.x + 0.3, y: o.y + 4.6))
    p.addLine(to: CGPoint(x: o.x - 1.0, y: o.y + 8))
    p.addLine(to: CGPoint(x: o.x + 2.6, y: o.y + 3.2))
    p.addLine(to: CGPoint(x: o.x + 0.5, y: o.y + 3.2))
    p.closeSubpath()
    return p
}

let litKey = rgb(0x5A8FD8), iris = rgb(0xF2C14E), boltFill = rgb(0xFFD23F), boltEdge = rgb(0xB8860B)

for r in shadowRadii {
    for k in shadowScales {
        let m = shadowSide / 2 / k   // the image's center, in canvas units
        // A lit keycap (`KeyboardLayers`): fill and edge in the key's color, `shadowPath` = its path.
        render("path_r\(r)_k\(k)", k: k, width: shadowSide, height: shadowSide, dir: "shadow") { c in
            let cap = CGPath(roundedRect: CGRect(x: m - 5.5, y: m - 3.5, width: 11, height: 7), cornerWidth: 1.7, cornerHeight: 1.5,
                             transform: nil)
            let key = shape(cap, fill: litKey, stroke: litKey, width: 0.35)
            shadowed(key, color: litKey, opacity: 0.8, radius: r, path: cap)
            c.addSublayer(key)
        }
        // From the content's alpha: the night eye glow (a 0.35-alpha fill) and the charging bolt
        // (fill + 0.35 edge).
        render("alpha_r\(r)_k\(k)", k: k, width: shadowSide, height: shadowSide, dir: "shadow") { c in
            let glow = shape(ellipse(CGPoint(x: m - 4, y: m), 6.8, 7.0), fill: rgb(0xF2C14E, 0.35))
            shadowed(glow, color: iris, opacity: 0.95, radius: r)
            c.addSublayer(glow)
            let b = shape(bolt(CGPoint(x: m + 7, y: m - 4)), fill: boltFill, stroke: boltEdge, width: 0.35)
            shadowed(b, color: boltFill, opacity: 0.8, radius: r)
            c.addSublayer(b)
        }
    }
}

// The blur's fit data: a red shadow cast 24 pt left of a tall blue strip (its left edge at
// 44 pt), so each row shows the shadow's whole rising edge, centered between pixels 63 and 64.
for r in shadowRadii {
    for k in shadowScales {
        render("edge_r\(r)_k\(k)", k: k, width: 64, height: 8, dir: "shadow") { c in
            let strip = shape(CGPath(rect: CGRect(x: 44 / k, y: -10, width: 40 / k, height: 200), transform: nil), fill: rgb(0x0000FF))
            shadowed(strip, color: rgb(0xFF0000), opacity: 1, radius: r, offset: CGSize(width: -24 / k, height: 0))
            c.addSublayer(strip)
        }
    }
}

/// `CatRenderer.roundedFont`.
func roundedFont(size: CGFloat, weight: NSFont.Weight) -> NSFont {
    let base = NSFont.systemFont(ofSize: size, weight: weight)
    guard let d = base.fontDescriptor.withDesign(.rounded) else { return base }
    return NSFont(descriptor: d, size: size) ?? base
}

/// `LayerKit.upright`.
func upright(_ t: CALayer, frame: CGRect) {
    t.anchorPoint = CGPoint(x: 0.5, y: 0.5)
    t.bounds = CGRect(origin: .zero, size: frame.size)
    t.position = CGPoint(x: frame.midX, y: frame.midY)
    t.transform = CATransform3DMakeScale(1, -1, 1)
}

func textLayer(_ s: String, font: NSFont, size: CGFloat, color: CGColor, frame: CGRect) -> CATextLayer {
    let t = CATextLayer()
    t.string = s
    t.font = font
    t.fontSize = size
    t.alignmentMode = .center
    t.truncationMode = .none
    t.foregroundColor = color
    upright(t, frame: frame)
    return t
}

// The key pop-up (`CatRenderer.pop`) as the model tree holds it, opaque: shadow α 0.3, r 2,
// offset (0, 1), with its label. Its text width is dumped into text_metrics.txt.
var popupWidths = ""
for k in shadowScales {
    render("popup_k\(k)", k: k, width: shadowSide, height: shadowSide, dir: "shadow") { c in
        let m = shadowSide / 2 / k
        let fontSize = max(9.5, 9 / k)
        let font = roundedFont(size: fontSize, weight: .bold)
        let text = "W"
        let textWidth = (text as NSString).size(withAttributes: [.font: font]).width
        popupWidths += "popup \(k) \(f(fontSize)) \(f(textWidth))\n"
        let h = fontSize * 1.45, w = max(h, textWidth + 10)
        let tail: CGFloat = 2.4
        let bubble = CAShapeLayer()
        bubble.anchorPoint = CGPoint(x: 0.5, y: 1)
        bubble.bounds = CGRect(x: 0, y: 0, width: w, height: h + tail)
        bubble.position = CGPoint(x: m, y: m + (h + tail) / 2)
        let path = CGMutablePath()
        path.addRoundedRect(in: CGRect(x: 0, y: 0, width: w, height: h), cornerWidth: h / 2, cornerHeight: h / 2)
        path.move(to: CGPoint(x: w / 2 - 2.6, y: h - 0.5))
        path.addLine(to: CGPoint(x: w / 2, y: h + tail))
        path.addLine(to: CGPoint(x: w / 2 + 2.6, y: h - 0.5))
        path.closeSubpath()
        bubble.path = path
        bubble.fillColor = iris
        shadowed(bubble, color: CGColor(gray: 0, alpha: 1), opacity: 0.3, radius: 2, offset: CGSize(width: 0, height: 1), path: path)
        bubble.addSublayer(textLayer(text, font: font, size: fontSize, color: rgb(0x2B2118),
                                     frame: CGRect(x: 0, y: (h - fontSize * 1.22) / 2 + 0.2, width: w, height: fontSize * 1.25)))
        c.addSublayer(bubble)
    }
}

/// The ANSI keyboard's key pitch on the canvas: `keyAreaWidth / 14.5` wide, × `perspective` tall.
let pitch = CGSize(width: 156 / 14.5, height: 156 / 14.5 * 0.62)

/// 16 × 4 keys from (2, 2): the inset keycap rects, as `KeyboardLayers.rebuild` makes them.
func keyRects() -> [CGRect] {
    var out: [CGRect] = []
    for row in 0..<4 {
        for col in 0..<16 {
            out.append(CGRect(x: 2 + CGFloat(col) * pitch.width, y: 2 + CGFloat(row) * pitch.height, width: pitch.width,
                              height: pitch.height).insetBy(dx: 0.55, dy: 0.45))
        }
    }
    return out
}

// The backlight's underglow: 64 overlapping rounded rects in one path (fill and shadow, layer
// opacity 0.3), between the keyboard body and the keycaps.
for k in shadowScales {
    let w = ((16 * pitch.width + 4) * k).rounded(.up), h = ((4 * pitch.height + 4) * k).rounded(.up)
    render("underglow_k\(k)", k: k, width: w, height: h, dir: "shadow") { c in
        c.addSublayer(shape(CGPath(rect: CGRect(x: 0, y: 0, width: 200, height: 172), transform: nil), fill: rgb(0x2A2D34)))
        let glow = CGMutablePath()
        for r in keyRects() {
            glow.addRoundedRect(in: r.insetBy(dx: -0.7, dy: -0.7), cornerWidth: 1.2, cornerHeight: 1.2)
        }
        let under = shape(glow, fill: rgb(0xF3F7FF))
        shadowed(under, color: rgb(0xF3F7FF), opacity: 0.9, radius: 1.4, path: glow)
        under.opacity = 0.3
        c.addSublayer(under)
        for r in keyRects() {
            c.addSublayer(shape(CGPath(roundedRect: r, cornerWidth: 1.7, cornerHeight: 1.5, transform: nil), fill: rgb(0x3A3F4A),
                                stroke: rgb(0x4A5060), width: 0.35))
        }
    }
}

// The ground shadows (`CatRenderer.layoutShadows`): shadow-only layers (no fill, a
// `shadowPath`) in a rasterized group, under a keyboard body.
render("ground_k0.7", k: 0.7, width: shadowSide, height: shadowSide, dir: "shadow") { c in
    let base = CGRect(x: 6, y: 10, width: 45, height: 28)
    let g = group()
    for (rect, corner, opacity, radius) in [(CGRect(x: base.minX - 2, y: base.maxY - 6, width: base.width + 4, height: 14), 7.0, 0.18, 6.0),
                                            (CGRect(x: base.minX + 3, y: base.maxY + 0.5, width: base.width - 6, height: 3), 1.5, 0.35, 1.5)]
        as [(CGRect, CGFloat, Float, CGFloat)] {
        let s = CAShapeLayer()   // `LayerKit.shape(c)` with `fillColor = nil` and no path
        configure(s)
        s.lineCap = .round
        s.lineJoin = .round
        s.fillColor = nil
        shadowed(s, color: CGColor(gray: 0, alpha: 1), opacity: opacity, radius: radius,
                 path: CGPath(roundedRect: rect, cornerWidth: corner, cornerHeight: corner, transform: nil))
        g.addSublayer(s)
    }
    g.shouldRasterize = true
    g.rasterizationScale = 2 * 0.7
    c.addSublayer(g)
    c.addSublayer(shape(CGPath(roundedRect: base, cornerWidth: 5.5, cornerHeight: 5, transform: nil), fill: rgb(0x2A2D34)))
}

// A layer's own opacity with a shadow (offset so it shows past the content): (a) a fill, (b) a
// fill + stroke, both at opacity 0.5; (c) a shadowed fill inside a group at opacity 0.5.
render("opacity_k1.2", k: 1.2, width: shadowSide, height: shadowSide, dir: "shadow") { c in
    let red = rgb(0xD9473B), blue = rgb(0x3A6EA5)
    let a = shape(CGPath(rect: CGRect(x: 3, y: 3, width: 10, height: 8), transform: nil), fill: blue)
    shadowed(a, color: red, opacity: 1, radius: 1.4, offset: CGSize(width: 1.5, height: 1.5))
    a.opacity = 0.5
    c.addSublayer(a)
    let b = shape(CGPath(rect: CGRect(x: 19, y: 3, width: 10, height: 8), transform: nil), fill: blue, stroke: ink, width: 1.0)
    shadowed(b, color: red, opacity: 1, radius: 1.4, offset: CGSize(width: 1.5, height: 1.5))
    b.opacity = 0.5
    c.addSublayer(b)
    let g = group()
    g.opacity = 0.5
    let inner = shape(CGPath(rect: CGRect(x: 11, y: 19, width: 10, height: 8), transform: nil), fill: blue)
    shadowed(inner, color: red, opacity: 1, radius: 1.4, offset: CGSize(width: 1.5, height: 1.5))
    g.addSublayer(inner)
    c.addSublayer(g)
}

// MARK: - Text (tests/text.rs): CoreText metrics, and labels into cg/text/

var metrics = "# CoreText metrics, dumped by cg_refs.swift (sizes in points = canvas units).\n"
metrics += "# weight <NSFont.Weight> <wght of SF> <wght of SF Rounded>\n"
metrics += "# opsz <size> <SF's opsz>\n"
metrics += "# = <name> <kind> <size> <NSFont.Weight>, then `font <PostScript name> ascent <a> descent <d> leading <l>`,\n"
metrics += "#   then one `run` per string: its scalars (hex), the CTLine width, NSString's width, and per glyph\n"
metrics += "#   `| <font> <glyph id> <advance>`.\n"
metrics += "# popup <k> <font size> <NSString width of \"W\">: the pop-up cases' bubble widths (cg/shadow/popup_k*).\n"

func axisValues(_ font: NSFont) -> [String: Double] {
    let ct = font as CTFont
    let v = CTFontCopyVariation(ct) as? [NSNumber: NSNumber] ?? [:]
    var out: [String: Double] = [:]
    for a in (CTFontCopyVariationAxes(ct) as? [[String: Any]]) ?? [] {
        let id = a[kCTFontVariationAxisIdentifierKey as String] as! NSNumber
        let t = id.uint32Value
        let tag = String(bytes: [UInt8(t >> 24), UInt8((t >> 16) & 255), UInt8((t >> 8) & 255), UInt8(t & 255)], encoding: .ascii)!
        out[tag] = v[id]?.doubleValue ?? (a[kCTFontVariationAxisDefaultValueKey as String] as! NSNumber).doubleValue
    }
    return out
}

for (name, w) in [("ultraLight", NSFont.Weight.ultraLight), ("thin", .thin), ("light", .light), ("regular", .regular),
                  ("medium", .medium), ("semibold", .semibold), ("bold", .bold), ("heavy", .heavy), ("black", .black)] {
    let sys = axisValues(NSFont.systemFont(ofSize: 12, weight: w))["wght"]!
    let rounded = axisValues(roundedFont(size: 12, weight: w))["wght"]!
    metrics += "weight \(f(w.rawValue)) \(f(sys)) \(f(rounded)) # \(name)\n"
}
for size in [3.4, 4.6, 6, 9.5, 12, 17, 20, 28, 30, 96, 120] as [CGFloat] {
    metrics += "opsz \(f(size)) \(f(axisValues(NSFont.systemFont(ofSize: size, weight: .semibold))["opsz"]!))\n"
}

func hexScalars(_ s: String) -> String {
    s.unicodeScalars.map { String(format: "%04X", $0.value) }.joined(separator: ",")
}

func dumpFont(_ name: String, kind: String, size: CGFloat, weight: NSFont.Weight, _ strings: [String]) {
    let font = kind == "rounded" ? roundedFont(size: size, weight: weight) : NSFont.systemFont(ofSize: size, weight: weight)
    let ct = font as CTFont
    metrics += "= \(name) \(kind) \(f(size)) \(f(weight.rawValue))\n"
    metrics += "font \(CTFontCopyPostScriptName(ct)) ascent \(f(CTFontGetAscent(ct))) descent \(f(CTFontGetDescent(ct))) leading \(f(CTFontGetLeading(ct)))\n"
    for s in strings {
        let line = CTLineCreateWithAttributedString(NSAttributedString(string: s, attributes: [.font: font]))
        let width = CTLineGetTypographicBounds(line, nil, nil, nil)
        let ns = (s as NSString).size(withAttributes: [.font: font]).width
        var row = "run \(hexScalars(s)) width \(f(width)) ns \(f(ns))"
        for run in CTLineGetGlyphRuns(line) as! [CTRun] {
            let attrs = CTRunGetAttributes(run) as! [String: Any]
            let rf = attrs[kCTFontAttributeName as String] as! CTFont
            let n = CTRunGetGlyphCount(run)
            var glyphs = [CGGlyph](repeating: 0, count: n)
            var advances = [CGSize](repeating: .zero, count: n)
            CTRunGetGlyphs(run, CFRange(location: 0, length: n), &glyphs)
            CTRunGetAdvances(run, CFRange(location: 0, length: n), &advances)
            for i in 0..<n {
                row += " | \(CTFontCopyPostScriptName(rf)) \(glyphs[i]) \(f(advances[i].width))"
            }
        }
        metrics += row + "\n"
    }
}

let letters = (0..<26).map { String(UnicodeScalar(65 + $0)!) } + (0..<10).map { String($0) }
let symbols = ["=", "-", "]", "[", "'", ";", "\\", ",", "/", ".", "`", "§", "¥", "_",
               "⌘", "⇧", "⏎", "⌫", "⇥", "⇪", "←", "↑", "↓", "→", "⌃", "⌥"]
let words = ["W", "a", "g", "?", "1", "hello", "AV", "Wo", "Ty", "w"]
// Key labels: a single letter or digit is 4.6 semibold; any other single character 3.4
// semibold; longer labels 3.4 medium (`KeyboardLayers.layoutLabels`).
dumpFont("key_letter", kind: "system", size: 4.6, weight: .semibold, letters + ["AV", "To"])
dumpFont("key_symbol", kind: "system", size: 3.4, weight: .semibold, symbols)
dumpFont("key_word", kind: "system", size: 3.4, weight: .medium, ["fn", "ab", "AV", "Esc"])
// Pop-ups: SF Rounded bold at max(9.5, 9/k): 9.5 from k ≈ 0.95 up, 12.857 at Small.
dumpFont("popup_large", kind: "rounded", size: 9.5, weight: .bold, words)
dumpFont("popup_small", kind: "rounded", size: 9 / 0.7, weight: .bold, words)
// The Zzz: SF Rounded semibold 6, 8 and 10.
for s in [6, 8, 10] as [CGFloat] {
    dumpFont("zzz_\(Int(s))", kind: "rounded", size: s, weight: .semibold, ["z"])
}
metrics += popupWidths
try metrics.write(to: out.appendingPathComponent("text_metrics.txt"), atomically: true, encoding: .utf8)
print("wrote cg/text_metrics.txt")

// Labels as the app lays them out (`LayerKit.upright`, centered), black on clear, each in its
// own image: tests/text.rs compares where the ink lands.
let labelSide: CGFloat = 48   // points; 96 px
let keyCap = CGRect(x: 10, y: 12, width: pitch.width, height: pitch.height).insetBy(dx: 0.55, dy: 0.45)
let black = CGColor(gray: 0, alpha: 1)
for (name, k, text, kind, size, weight, frame) in [
    ("key_A", 1.2, "A", "system", 4.6, NSFont.Weight.semibold, CGRect(x: keyCap.minX, y: keyCap.midY - 4.6 * 0.62, width: keyCap.width, height: 4.6 * 1.3)),
    ("key_cmd", 1.2, "⌘", "system", 3.4, .semibold, CGRect(x: keyCap.minX, y: keyCap.midY - 3.4 * 0.62, width: keyCap.width, height: 3.4 * 1.3)),
    ("key_word", 1.6, "Esc", "system", 3.4, .medium, CGRect(x: keyCap.minX, y: keyCap.midY - 3.4 * 0.62, width: keyCap.width, height: 3.4 * 1.3)),
    ("popup_W", 0.7, "W", "rounded", 9 / 0.7, .bold, CGRect(x: 8, y: 20, width: 30, height: 9 / 0.7 * 1.25)),
    ("popup_hello", 1.2, "hello", "rounded", 9.5, .bold, CGRect(x: 4, y: 12, width: 32, height: 9.5 * 1.25)),
    ("zzz", 1.2, "z", "rounded", 8, .semibold, CGRect(x: 12, y: 10, width: 12, height: 8 * 1.3)),
] as [(String, CGFloat, String, String, CGFloat, NSFont.Weight, CGRect)] {
    render(name, k: k, width: labelSide, height: labelSide, dir: "text") { c in
        let font = kind == "rounded" ? roundedFont(size: size, weight: weight) : NSFont.systemFont(ofSize: size, weight: weight)
        c.addSublayer(textLayer(text, font: font, size: size, color: black, frame: frame))
    }
}
