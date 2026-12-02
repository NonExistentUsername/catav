import AppKit
import CatKit
import ImageIO
import UniformTypeIdentifiers

// catsnap — renders the cat in scripted scenarios to PNG frames and a contact sheet.
// Usage: catsnap --scenario typing [--out build/snaps] [--size 360] [--theme ink:gold:none:spaceGray] [--bg wallpaper|light|dark]
//                [--video]   (also writes <scenario>.mp4 at 30 fps; needs ffmpeg)
//                [--trace]   (prints why the cat did what it did, frame by frame)

@MainActor
struct Snap {
    var scenario = "typing"
    var out = "build/snaps"
    var size: CGFloat = 360
    var theme = CatTheme.ink
    var background = "wallpaper"
    var video = false
    /// Print why the cat did what it did (`Decision`s), frame by frame.
    var trace = false

    init(args: [String]) {
        var i = 1
        while i < args.count {
            let v = i + 1 < args.count ? args[i + 1] : ""
            switch args[i] {
            case "--scenario": scenario = v; i += 1
            case "--out": out = v; i += 1
            case "--size": size = CGFloat(Double(v) ?? 360); i += 1
            case "--bg": background = v; i += 1
            case "--video": video = true
            case "--trace": trace = true
            case "--theme":
                let p = v.split(separator: ":").map(String.init)
                theme = CatTheme(fur: p.count > 0 ? FurColor(rawValue: p[0]) ?? .ink : .ink,
                                 eyes: p.count > 1 ? EyeColor(rawValue: p[1]) ?? .gold : .gold,
                                 accessory: p.count > 2 ? Accessory(rawValue: p[2]) ?? .none : .none,
                                 keyboard: p.count > 3 ? KeyboardFinish(rawValue: p[3]) ?? .spaceGray : .spaceGray)
                i += 1
            default: break
            }
            i += 1
        }
    }

    func makeView(_ theme: CatTheme, config: BrainConfig = BrainConfig()) -> CatView {
        let v = CatView(geometry: .make(.ansi), theme: theme, config: config, clock: .manual)
        if trace {
            v.tracing = true
            v.onDecision = { t, decision in print(String(format: "%6.2fs  ", t) + decision.description) }
        }
        v.frame = CGRect(x: 0, y: 0, width: size, height: size * 172 / 200)
        v.layoutSubtreeIfNeeded()
        return v
    }

    func run() throws {
        try FileManager.default.createDirectory(atPath: out, withIntermediateDirectories: true)
        if scenario == "icon" {
            try IconMaker.writeIconSet(to: out)
            return
        }
        if scenario == "gallery" {
            var frames: [(String, CGImage)] = []
            for (label, theme) in Scenarios.galleryThemes() {
                let v = makeView(theme)
                var t = 0.0
                for e in (Scenarios.key(.f, "f", at: 0.6) + Scenarios.key(.j, "j", at: 0.75)).sorted(by: { $0.t < $1.t }) {
                    v.advance(by: max(0, e.t - t), fps: 60); t = e.t; e.ev.apply(v)
                }
                v.advance(by: 0.04, fps: 60)
                if let img = v.snapshot(scale: 2) { frames.append((label, img)) }
            }
            try writeSheet(frames, name: "gallery")
            return
        }
        if scenario.hasPrefix("preview:") {
            try runPreview(String(scenario.dropFirst("preview:".count)))
            return
        }
        guard let sc = Scenarios.named(scenario) else {
            FileHandle.standardError.write(Data("Unknown scenario \(scenario)\n".utf8))
            exit(2)
        }
        if video { try writeVideo(sc) }
        let v = makeView(sc.theme ?? theme, config: sc.config)
        var events = sc.events.sorted { $0.t < $1.t }
        var t = 0.0
        var frames: [(String, CGImage)] = []
        for capture in sc.captures {
            while let e = events.first, e.t <= capture {
                v.advance(by: max(0, e.t - t), fps: sc.fps); t = max(t, e.t)
                e.ev.apply(v); events.removeFirst()
            }
            v.advance(by: max(0, capture - t), fps: sc.fps); t = max(t, capture)
            if let img = v.snapshot(scale: 2) { frames.append((String(format: "%.2fs · %@", capture, describe(v.mode)), img)) }
        }
        for (i, f) in frames.enumerated() {
            try writePNG(f.1, to: "\(out)/\(safe(scenario))-\(String(format: "%02d", i + 1)).png")
        }
        try writeSheet(frames, name: safe(scenario))
    }

    /// `preview:<module>.<id>`: a feature's Settings preview, as the stage plays it (default options),
    /// 12 frames over the part the stage shows.
    func runPreview(_ name: String) throws {
        let parts = name.split(separator: ".", maxSplits: 1).map(String.init)
        guard parts.count == 2,
              let module = BehaviorCatalog.standard.modules.first(where: { $0.id.name == parts[0] }),
              let preview = module.previews.first(where: { $0.id == parts[1] }) else {
            FileHandle.standardError.write(Data("Unknown preview \(name)\n".utf8))
            exit(2)
        }
        let player = PreviewPlayer(preview, of: module.id, options: ModuleSettings(), theme: theme,
                                   geometry: .make(.ansi), clock: .manual)
        let v = player.view
        v.frame = CGRect(x: 0, y: 0, width: size, height: size * 172 / 200)
        v.layoutSubtreeIfNeeded()
        player.start()
        var frames: [(String, CGImage)] = []
        for i in 0..<12 {
            let target = preview.skip + preview.length * Double(i) / 11
            let d = target - player.sceneTime
            if d > 0 { v.advance(by: d, fps: 30) }
            if let img = v.snapshot(scale: 2) {
                frames.append((String(format: "%.2fs · %@", player.sceneTime, String(describing: v.mode)), img))
            }
        }
        let file = safe("preview-\(name)")
        for (i, f) in frames.enumerated() {
            try writePNG(f.1, to: "\(out)/\(file)-\(String(format: "%02d", i + 1)).png")
        }
        try writeSheet(frames, name: file)
        print("\(module.id).\(preview.id): reached \(player.reached) of \(preview.shows.count) (\(preview.shows.map(\.description).joined(separator: ", ")))")
    }

    /// 30 fps MP4 of the scenario's last ~15 s (long scenes skip ahead without rendering).
    func writeVideo(_ sc: Scenario) throws {
        let v = makeView(sc.theme ?? theme, config: sc.config)
        let end = (sc.captures.last ?? 2) + 0.5
        let start = max(0, max(sc.captures.first ?? 0, end - 15.5) - 0.5)
        let dir = "\(out)/\(safe(sc.name))-frames"
        try? FileManager.default.removeItem(atPath: dir)
        try FileManager.default.createDirectory(atPath: dir, withIntermediateDirectories: true)
        var events = sc.events.sorted { $0.t < $1.t }
        var t = 0.0, n = 0
        func runEvents(until time: Double) {
            while let e = events.first, e.t <= time {
                v.advance(by: max(0, e.t - t), fps: sc.fps); t = max(t, e.t)
                e.ev.apply(v); events.removeFirst()
            }
        }
        runEvents(until: start)
        v.advance(by: max(0, start - t), fps: sc.fps); t = start
        while t < end {
            let next = t + 1.0 / 30
            runEvents(until: next)
            v.advance(by: max(0, next - t), fps: 60); t = next
            if let img = v.snapshot(scale: 2), let framed = onBackground(img) {
                try writePNG(framed, to: "\(dir)/\(String(format: "%04d", n)).png"); n += 1
            }
        }
        let ff = Process()
        ff.executableURL = URL(fileURLWithPath: "/usr/bin/env")
        ff.arguments = ["ffmpeg", "-y", "-loglevel", "error", "-framerate", "30", "-i", "\(dir)/%04d.png",
                        "-vf", "scale=trunc(iw/2)*2:trunc(ih/2)*2", "-pix_fmt", "yuv420p", "\(out)/\(safe(sc.name)).mp4"]
        try ff.run()
        ff.waitUntilExit()
        try? FileManager.default.removeItem(atPath: dir)
        print(ff.terminationStatus == 0 ? "wrote \(out)/\(safe(sc.name)).mp4 (\(n) frames)" : "ffmpeg failed for \(sc.name)")
    }

    func onBackground(_ img: CGImage) -> CGImage? {
        guard let ctx = CGContext(data: nil, width: img.width, height: img.height, bitsPerComponent: 8, bytesPerRow: 0,
                                  space: CGColorSpace(name: CGColorSpace.sRGB)!,
                                  bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else { return nil }
        let r = CGRect(x: 0, y: 0, width: img.width, height: img.height)
        drawBackground(ctx, r)
        ctx.draw(img, in: r)
        return ctx.makeImage()
    }

    private func describe(_ m: Mode) -> String { String(describing: m) }
    private func safe(_ s: String) -> String { s.replacingOccurrences(of: ":", with: "-") }

    func writePNG(_ image: CGImage, to path: String) throws {
        let url = URL(fileURLWithPath: path) as CFURL
        guard let dest = CGImageDestinationCreateWithURL(url, UTType.png.identifier as CFString, 1, nil) else { return }
        CGImageDestinationAddImage(dest, image, nil)
        CGImageDestinationFinalize(dest)
    }

    func drawBackground(_ ctx: CGContext, _ rect: CGRect) {
        let space = CGColorSpace(name: CGColorSpace.sRGB)!
        let colors: [CGColor]
        switch background {
        case "light": colors = [CGColor(gray: 0.96, alpha: 1), CGColor(gray: 0.9, alpha: 1)]
        case "dark": colors = [CGColor(gray: 0.16, alpha: 1), CGColor(gray: 0.1, alpha: 1)]
        default:
            colors = [CGColor(red: 0.27, green: 0.37, blue: 0.62, alpha: 1), CGColor(red: 0.47, green: 0.36, blue: 0.66, alpha: 1),
                      CGColor(red: 0.85, green: 0.52, blue: 0.5, alpha: 1)]
        }
        let g = CGGradient(colorsSpace: space, colors: colors as CFArray, locations: nil)!
        ctx.saveGState()
        ctx.clip(to: rect)
        ctx.drawLinearGradient(g, start: CGPoint(x: rect.minX, y: rect.maxY), end: CGPoint(x: rect.maxX, y: rect.minY), options: [])
        ctx.restoreGState()
    }

    func writeSheet(_ frames: [(String, CGImage)], name: String) throws {
        guard let first = frames.first?.1 else { return }
        let cols = min(4, frames.count), rows = (frames.count + cols - 1) / cols
        let cw = first.width, ch = first.height + 44, pad = 16
        let W = cols * cw + (cols + 1) * pad, H = rows * ch + (rows + 1) * pad
        let ctx = CGContext(data: nil, width: W, height: H, bitsPerComponent: 8, bytesPerRow: 0,
                            space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
        ctx.setFillColor(CGColor(gray: 0.12, alpha: 1))
        ctx.fill(CGRect(x: 0, y: 0, width: W, height: H))
        let nsctx = NSGraphicsContext(cgContext: ctx, flipped: false)
        for (i, (label, img)) in frames.enumerated() {
            let c = i % cols, r = i / cols
            let x = pad + c * (cw + pad)
            let y = H - pad - (r + 1) * ch - r * pad
            let cell = CGRect(x: x, y: y + 44, width: cw, height: img.height)
            drawBackground(ctx, cell)
            ctx.draw(img, in: cell)
            NSGraphicsContext.saveGraphicsState()
            NSGraphicsContext.current = nsctx
            (label as NSString).draw(at: CGPoint(x: x + 6, y: y + 12), withAttributes: [
                .font: NSFont.monospacedSystemFont(ofSize: 22, weight: .medium), .foregroundColor: NSColor(white: 0.85, alpha: 1),
            ])
            NSGraphicsContext.restoreGraphicsState()
        }
        if let img = ctx.makeImage() { try writePNG(img, to: "\(out)/\(name)-sheet.png") }
        print("wrote \(out)/\(name)-sheet.png (\(frames.count) frames)")
    }
}

MainActor.assumeIsolated {
    do { try Snap(args: CommandLine.arguments).run() } catch {
        FileHandle.standardError.write(Data("catsnap: \(error)\n".utf8))
        exit(1)
    }
}
