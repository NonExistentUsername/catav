import AppKit
import CatKit
import ImageIO
import UniformTypeIdentifiers

/// Renders the app icon: the Ink cat peeking over its keyboard, one gold key lit,
/// inside a macOS squircle with the standard 1024 grid (824 pt body, soft shadow).
@MainActor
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

    static func catArt(pixels: CGFloat) -> CGImage? {
        // Crop of the canvas around head, paws and the top of the keyboard.
        let crop = CGRect(x: 34, y: 8, width: 132, height: 132)
        let scale = pixels / crop.width
        let v = CatView(geometry: .make(.ansi), theme: .ink, config: BrainConfig(), clock: .manual)
        v.frame = CGRect(x: 0, y: 0, width: 200, height: 172)
        v.advance(by: 1.2, fps: 60)
        v.renderer.setKey(.g, down: true)
        guard let full = v.snapshot(scale: scale) else { return nil }
        let r = CGRect(x: crop.minX * scale, y: crop.minY * scale, width: crop.width * scale, height: crop.height * scale)
        return full.cropping(to: r)
    }

    static func render(size: Int) -> CGImage? {
        let s = CGFloat(size)
        let ctx = CGContext(data: nil, width: size, height: size, bitsPerComponent: 8, bytesPerRow: 0,
                            space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
        let k = s / 1024
        let body = CGRect(x: 100 * k, y: 100 * k, width: 824 * k, height: 824 * k)
        let shape = superellipse(in: body)

        // Drop shadow per the macOS icon template.
        ctx.saveGState()
        ctx.setShadow(offset: CGSize(width: 0, height: -10 * k), blur: 24 * k, color: CGColor(gray: 0, alpha: 0.32))
        ctx.addPath(shape)
        ctx.setFillColor(CGColor(gray: 0.1, alpha: 1))
        ctx.fillPath()
        ctx.restoreGState()

        ctx.saveGState()
        ctx.addPath(shape)
        ctx.clip()
        let space = CGColorSpace(name: CGColorSpace.sRGB)!
        // Night-sky backdrop (y up: top color last).
        let bg = CGGradient(colorsSpace: space, colors: [
            CGColor(red: 0.075, green: 0.078, blue: 0.11, alpha: 1),
            CGColor(red: 0.20, green: 0.21, blue: 0.33, alpha: 1),
            CGColor(red: 0.33, green: 0.30, blue: 0.47, alpha: 1),
        ] as CFArray, locations: [0, 0.55, 1])!
        ctx.drawLinearGradient(bg, start: CGPoint(x: body.midX, y: body.minY), end: CGPoint(x: body.midX, y: body.maxY), options: [])
        // Soft glow behind the head so the black cat reads.
        let glow = CGGradient(colorsSpace: space, colors: [
            CGColor(red: 0.62, green: 0.58, blue: 0.86, alpha: 0.55), CGColor(red: 0.62, green: 0.58, blue: 0.86, alpha: 0),
        ] as CFArray, locations: [0, 1])!
        let headCenter = CGPoint(x: body.midX, y: body.minY + body.height * 0.62)
        ctx.drawRadialGradient(glow, startCenter: headCenter, startRadius: 0, endCenter: headCenter, endRadius: body.width * 0.46, options: [])

        if let art = catArt(pixels: body.width * 1.02) {
            let w = CGFloat(art.width), h = CGFloat(art.height)
            let rect = CGRect(x: body.midX - w / 2, y: body.minY - h * 0.02, width: w, height: h)
            ctx.draw(art, in: rect)
        }
        ctx.restoreGState()

        // Hairline edge for definition on dark Docks.
        ctx.saveGState()
        ctx.addPath(shape)
        ctx.setStrokeColor(CGColor(gray: 1, alpha: 0.10))
        ctx.setLineWidth(max(1, 3 * k))
        ctx.strokePath()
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
        let contents: [String: Any] = ["images": images, "info": ["version": 1, "author": "catsnap"]]
        let data = try JSONSerialization.data(withJSONObject: contents, options: [.prettyPrinted, .sortedKeys])
        try data.write(to: URL(fileURLWithPath: dir).appendingPathComponent("Contents.json"))
        print("wrote icon set to \(dir)")
    }
}
