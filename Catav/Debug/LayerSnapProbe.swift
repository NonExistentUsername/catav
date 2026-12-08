import AppKit
import ImageIO
import MacShell
import UniformTypeIdentifiers

/// `-CatavLayerSnap <ops-dir> <png-dir>`: draws every frame `catav-snap --ops` wrote under
/// `<ops-dir>` with the Core Animation backend, at the size `catav-snap` draws its view, and quits.
///
/// Each frame is `<name>.ops`, the full op stream that builds it in an empty executor, beside
/// its sidecar `<name>.text.json`, whose `view` is the view to draw it at: width and height in
/// points and pixels per point (`catav-snap`'s: W × W·172/200 at 2×). `LayerExecutor.snapshot`
/// applies the stream to a fresh tree and draws it with `render(in:)`, as the view's
/// snapshot does: ⌊W·scale⌋ × ⌊H·scale⌋ pixels, bottom-aligned. The image is written
/// as `catav-snap` writes its frames, to `<png-dir>/<name>.png`, subdirectories kept. `make ca-parity`
/// compares them with `catav-snap`'s own.
///
/// Prints how many frames it drew and names those it couldn't (never what a stream holds: a
/// pop-up's text is typed characters). Exits 0 when every frame was drawn, 1 when one wasn't or
/// there were none, 2 on bad arguments.
@MainActor
enum LayerSnapProbe {
    static func run(arguments: [String]) -> Never {
        guard let flag = arguments.firstIndex(of: "-CatavLayerSnap"), arguments.count > flag + 2 else {
            print("LayerSnap: usage: Catav -CatavLayerSnap <ops-dir> <png-dir>")
            exit(2)
        }
        let ops = URL(fileURLWithPath: arguments[flag + 1], isDirectory: true)
        let png = URL(fileURLWithPath: arguments[flag + 2], isDirectory: true)
        guard let names = streams(under: ops) else {
            print("LayerSnap: can't read \(ops.path)")
            exit(2)
        }
        var failed = 0
        for name in names {
            let problem: String? = autoreleasepool {
                draw(name, from: ops, to: png)
            }
            if let problem {
                print("LayerSnap: \(name): \(problem)")
                failed += 1
            }
        }
        print("LayerSnap: drew \(names.count - failed) of \(names.count) frames into \(png.path)")
        exit(failed == 0 && !names.isEmpty ? 0 : 1)
    }

    /// The frames under `dir`, as paths relative to it without `.ops`, sorted.
    private static func streams(under dir: URL) -> [String]? {
        guard let walk = FileManager.default.enumerator(atPath: dir.path) else { return nil }
        var names: [String] = []
        while let path = walk.nextObject() as? String {
            if path.hasSuffix(".ops") { names.append(String(path.dropLast(4))) }
        }
        return names.sorted()
    }

    /// Draws frame `name` into `<png>/<name>.png`. Nil when it did, else what went wrong.
    private static func draw(_ name: String, from ops: URL, to png: URL) -> String? {
        guard let stream = try? Data(contentsOf: ops.appendingPathComponent("\(name).ops")) else {
            return "the stream can't be read"
        }
        guard let view = view(ops.appendingPathComponent("\(name).text.json")) else {
            return "its sidecar gives no view to draw at"
        }
        guard let image = LayerExecutor.snapshot(canvasSize: view.size, scale: view.scale, stream: stream) else {
            return "the executor drew nothing (a malformed stream or an empty view)"
        }
        let out = png.appendingPathComponent("\(name).png")
        do {
            try FileManager.default.createDirectory(at: out.deletingLastPathComponent(), withIntermediateDirectories: true)
        } catch {
            return "can't make its directory"
        }
        // As `catav-snap`'s PNG writer does.
        guard let dest = CGImageDestinationCreateWithURL(out as CFURL, UTType.png.identifier as CFString, 1, nil) else {
            return "can't write \(out.path)"
        }
        CGImageDestinationAddImage(dest, image, nil)
        return CGImageDestinationFinalize(dest) ? nil : "can't write \(out.path)"
    }

    /// The sidecar's `view`: `[width, height, scale]`, finite and positive.
    private static func view(_ sidecar: URL) -> (size: CGSize, scale: CGFloat)? {
        struct Sidecar: Decodable {
            var view: [Double]?
        }
        guard let data = try? Data(contentsOf: sidecar),
              let v = (try? JSONDecoder().decode(Sidecar.self, from: data))?.view,
              v.count == 3, v.allSatisfy({ $0.isFinite && $0 > 0 })
        else { return nil }
        return (CGSize(width: v[0], height: v[1]), CGFloat(v[2]))
    }
}
