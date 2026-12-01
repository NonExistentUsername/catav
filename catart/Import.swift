import CatKit
import Foundation

/// `catart import <file.svg> --out <dir>`: validates the illustrator's SVG, lists every problem at
/// once, and writes the art bundle (manifest.json + parts/*.svg) only when there are none.
@MainActor
func importArt(_ args: [String]) throws -> Int32 {
    guard args.count > 2, let i = args.firstIndex(of: "--out"), i + 1 < args.count else {
        print("usage: catart import <file.svg> --out <bundle dir>")
        return 2
    }
    let svg = try String(contentsOfFile: args[2], encoding: .utf8)
    let r = ArtImporter.run(svg: svg)
    guard r.problems.isEmpty, let manifest = r.manifest else {
        print("\(r.problems.count) problem\(r.problems.count == 1 ? "" : "s") in \(args[2]):")
        for p in r.problems { print("  • \(p)") }
        return 1
    }
    let out = URL(fileURLWithPath: args[i + 1])
    try? FileManager.default.removeItem(at: out)
    try ArtImporter.write(manifest: manifest, partSVGs: r.partSVGs, to: out)
    print("imported \(manifest.parts.count) parts and \(manifest.pivots.count) pivots into \(out.path)")
    return 0
}
