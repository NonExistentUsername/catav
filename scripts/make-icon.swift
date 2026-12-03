// Renders the app icon set: `swift scripts/make-icon.swift <dir>` (make icon OUT=<dir>) writes
// icon_<size>[@2x].png and Contents.json into <dir>. AppKit, CoreGraphics and ImageIO only.
import AppKit
import ImageIO
import UniformTypeIdentifiers

/// Renders the app icon: the Ink cat peeking over its keyboard, one gold key lit,
/// inside a macOS squircle with the standard 1024 grid (824 pt body, soft shadow).
enum IconMaker {
    static func superellipse(in rect: CGRect, n: CGFloat = 5) -> CGPath {
        let path = CGMutablePath()
        let a = rect.width / 2, b = rect.height / 2, c = CGPoint(x: rect.midX, y: rect.midY)
        let steps = 720
        for i in 0...steps {
            let t = CGFloat(i) / CGFloat(steps) * 2 * .pi
            let ct = cos(t), st = sin(t)
            let x = c.x + a * (ct < 0 ? -1 : 1) * pow(abs(ct), 2 / n)
            let y = c.y + b * (st < 0 ? -1 : 1) * pow(abs(st), 2 / n)
            if i == 0 { path.move(to: CGPoint(x: x, y: y)) } else { path.addLine(to: CGPoint(x: x, y: y)) }
        }
        path.closeSubpath()
        return path
    }

    /// The icon artwork, drawn for the icon (not a screenshot): a bold black cat peeking over a
    /// keyboard on a warm gold field, one key lit. Coordinates are on a full-bleed 1024 grid,
    /// y down, mapped into the squircle body.
    static func drawArt(in ctx: CGContext, body: CGRect) {
        let k = body.width / 1024
        func P(_ x: CGFloat, _ y: CGFloat) -> CGPoint { CGPoint(x: body.minX + x * k, y: body.maxY - y * k) }
        func R(_ x: CGFloat, _ y: CGFloat, _ w: CGFloat, _ h: CGFloat) -> CGRect {
            CGRect(x: body.minX + x * k, y: body.maxY - (y + h) * k, width: w * k, height: h * k)
        }
        func E(_ cx: CGFloat, _ cy: CGFloat, _ rx: CGFloat, _ ry: CGFloat) -> CGRect { R(cx - rx, cy - ry, 2 * rx, 2 * ry) }
        let space = CGColorSpace(name: CGColorSpace.sRGB)!
        func rgb(_ hex: UInt32, _ a: CGFloat = 1) -> CGColor {
            CGColor(colorSpace: space, components: [CGFloat((hex >> 16) & 0xFF) / 255, CGFloat((hex >> 8) & 0xFF) / 255, CGFloat(hex & 0xFF) / 255, a])!
        }

        // Field: warm gold, lighter at the top.
        let field = CGGradient(colorsSpace: space, colors: [rgb(0xF2B33D), rgb(0xFFE07A)] as CFArray, locations: [0, 1])!
        ctx.drawLinearGradient(field, start: CGPoint(x: body.midX, y: body.minY), end: CGPoint(x: body.midX, y: body.maxY), options: [])
        // Soft light behind the head.
        let glow = CGGradient(colorsSpace: space, colors: [rgb(0xFFF4C2, 0.75), rgb(0xFFF4C2, 0)] as CFArray, locations: [0, 1])!
        ctx.drawRadialGradient(glow, startCenter: P(512, 420), startRadius: 0, endCenter: P(512, 420), endRadius: 460 * k, options: [])

        let fur = rgb(0x1F1F22)
        // Body dome.
        let dome = CGMutablePath()
        dome.move(to: P(192, 1024))
        dome.addCurve(to: P(512, 640), control1: P(180, 760), control2: P(330, 640))
        dome.addCurve(to: P(832, 1024), control1: P(694, 640), control2: P(844, 760))
        dome.closeSubpath()
        ctx.addPath(dome); ctx.setFillColor(rgb(0x17171A)); ctx.fillPath()

        // Ears, then head.
        for s in [CGFloat(-1), 1] {
            let ear = CGMutablePath()
            let x = { (v: CGFloat) in 512 + s * (512 - v) }
            ear.move(to: P(x(250), 360))
            ear.addLine(to: P(x(300), 170))
            ear.addQuadCurve(to: P(x(352), 160), control: P(x(318), 120))
            ear.addLine(to: P(x(470), 300))
            ear.closeSubpath()
            ctx.addPath(ear); ctx.setFillColor(fur); ctx.fillPath()
            let inner = CGMutablePath()
            inner.move(to: P(x(292), 320))
            inner.addLine(to: P(x(320), 210))
            inner.addQuadCurve(to: P(x(346), 206), control: P(x(330), 186))
            inner.addLine(to: P(x(420), 296))
            inner.closeSubpath()
            ctx.addPath(inner); ctx.setFillColor(rgb(0x3B3036)); ctx.fillPath()
        }
        ctx.setFillColor(fur)
        ctx.fillEllipse(in: E(512, 470, 285, 240))
        // Gentle top light on the head.
        ctx.saveGState()
        ctx.addEllipse(in: E(512, 470, 285, 240)); ctx.clip()
        let sheen = CGGradient(colorsSpace: space, colors: [rgb(0xFFFFFF, 0), rgb(0xFFFFFF, 0.07)] as CFArray, locations: [0.5, 1])!
        ctx.drawLinearGradient(sheen, start: P(512, 710), end: P(512, 230), options: [])
        ctx.restoreGState()

        // Eyes: gold with an inner ring, slit pupils, a bright glint.
        for cx in [CGFloat(400), 624] {
            ctx.setFillColor(rgb(0xD4B93A)); ctx.fillEllipse(in: E(cx, 480, 66, 72))
            ctx.setFillColor(rgb(0xF2DC55)); ctx.fillEllipse(in: E(cx, 480, 58, 64))
            ctx.setFillColor(rgb(0x141416)); ctx.fillEllipse(in: E(cx, 482, 15, 56))
            ctx.setFillColor(rgb(0xFFFFFF)); ctx.fillEllipse(in: E(cx + 22, 448, 13, 13))
        }
        // Nose.
        let nose = CGMutablePath()
        nose.move(to: P(488, 586)); nose.addQuadCurve(to: P(536, 586), control: P(512, 578))
        nose.addQuadCurve(to: P(512, 614), control: P(526, 608)); nose.addQuadCurve(to: P(488, 586), control: P(498, 608))
        ctx.addPath(nose); ctx.setFillColor(rgb(0x6A4E58)); ctx.fillPath()

        // Keyboard slab with hinted keys and one lit key.
        let slab = R(40, 790, 944, 260)
        ctx.addPath(CGPath(roundedRect: slab, cornerWidth: 48 * k, cornerHeight: 48 * k, transform: nil))
        ctx.setFillColor(rgb(0x2C2C2E)); ctx.fillPath()
        ctx.setFillColor(rgb(0xFFFFFF, 0.10)); ctx.fill(R(80, 792, 864, 4))
        let keyColor = rgb(0x3E3E41)
        for (row, y) in [(0, CGFloat(820)), (1, 892), (2, 964)] {
            let n = 9, gap: CGFloat = 12, x0: CGFloat = 70 + (row == 1 ? 30 : 0)
            let w = (884 - (row == 1 ? 60 : 0) - gap * CGFloat(n - 1)) / CGFloat(n)
            for i in 0..<n {
                let r = R(x0 + CGFloat(i) * (w + gap), y, w, 60)
                ctx.addPath(CGPath(roundedRect: r, cornerWidth: 12 * k, cornerHeight: 12 * k, transform: nil))
                ctx.setFillColor(row == 0 && i == 4 ? rgb(0xF2DC55) : keyColor)
                ctx.fillPath()
            }
        }
        // Paws resting on the keyboard edge.
        for cx in [CGFloat(395), 629] {
            ctx.setFillColor(rgb(0x0C0C0E)); ctx.fillEllipse(in: E(cx, 790, 76, 52))
            ctx.setFillColor(fur); ctx.fillEllipse(in: E(cx, 786, 70, 46))
            ctx.setStrokeColor(rgb(0xFFFFFF, 0.16)); ctx.setLineWidth(7 * k); ctx.setLineCap(.round)
            for dx in [CGFloat(-20), 20] {
                ctx.move(to: P(cx + dx, 800)); ctx.addLine(to: P(cx + dx, 826))
            }
            ctx.strokePath()
        }
    }

    static func render(size: Int) -> CGImage? {
        let s = CGFloat(size)
        let ctx = CGContext(data: nil, width: size, height: size, bitsPerComponent: 8, bytesPerRow: 0,
                            space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
        let k = s / 1024
        // macOS icon template: 824-unit body centered on the 1024 canvas, soft drop shadow.
        let body = CGRect(x: 100 * k, y: 100 * k, width: 824 * k, height: 824 * k)
        let shape = superellipse(in: body)
        ctx.saveGState()
        ctx.setShadow(offset: CGSize(width: 0, height: -10 * k), blur: 24 * k, color: CGColor(gray: 0, alpha: 0.3))
        ctx.addPath(shape)
        ctx.setFillColor(CGColor(gray: 0.5, alpha: 1))
        ctx.fillPath()
        ctx.restoreGState()
        ctx.saveGState()
        ctx.addPath(shape)
        ctx.clip()
        drawArt(in: ctx, body: body)
        ctx.restoreGState()
        return ctx.makeImage()
    }

    static func writeIconSet(to dir: String) throws {
        try FileManager.default.createDirectory(atPath: dir, withIntermediateDirectories: true)
        let entries: [(size: Int, scale: Int)] = [(16, 1), (16, 2), (32, 1), (32, 2), (128, 1), (128, 2), (256, 1), (256, 2), (512, 1), (512, 2)]
        var images: [[String: String]] = []
        for e in entries {
            let px = e.size * e.scale
            let name = "icon_\(e.size)x\(e.size)\(e.scale == 2 ? "@2x" : "").png"
            guard let img = render(size: px) else { continue }
            let url = URL(fileURLWithPath: dir).appendingPathComponent(name) as CFURL
            if let dest = CGImageDestinationCreateWithURL(url, UTType.png.identifier as CFString, 1, nil) {
                CGImageDestinationAddImage(dest, img, nil)
                CGImageDestinationFinalize(dest)
            }
            images.append(["idiom": "mac", "size": "\(e.size)x\(e.size)", "scale": "\(e.scale)x", "filename": name])
        }
        let contents: [String: Any] = ["images": images, "info": ["version": 1, "author": "make-icon"]]
        let data = try JSONSerialization.data(withJSONObject: contents, options: [.prettyPrinted, .sortedKeys])
        try data.write(to: URL(fileURLWithPath: dir).appendingPathComponent("Contents.json"))
        print("wrote icon set to \(dir)")
    }
}

guard CommandLine.arguments.count == 2 else {
    FileHandle.standardError.write(Data("usage: swift scripts/make-icon.swift <dir>\n".utf8))
    exit(2)
}
do { try IconMaker.writeIconSet(to: CommandLine.arguments[1]) } catch {
    FileHandle.standardError.write(Data("make-icon: \(error)\n".utf8))
    exit(1)
}
