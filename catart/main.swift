import AppKit
import CatKit

// catart — the illustrated-art pipeline.
//   catart template    --out docs/art/catav-template.svg     the illustrator's template
//   catart placeholder --out build/art-placeholder.svg       plain stand-in art (dev only, never shipped)
//   catart import <file.svg> --out <bundle dir>              validate + split into an art bundle

@MainActor
func runCatart(_ args: [String]) throws -> Int32 {
    func value(_ flag: String) -> String? {
        guard let i = args.firstIndex(of: flag), i + 1 < args.count else { return nil }
        return args[i + 1]
    }
    let layout = CatLayout.standard, geometry = KeyboardGeometry.make(.ansi)
    guard args.count > 1 else {
        print("usage: catart template|placeholder --out <file> | catart import <svg> --out <dir>")
        return 2
    }
    switch args[1] {
    case "template", "placeholder":
        guard let out = value("--out") else { print("catart: --out is required"); return 2 }
        let svg = args[1] == "template" ? ArtTemplate.svg(layout: layout, geometry: geometry)
                                        : PlaceholderArt.svg(layout: layout, geometry: geometry)
        let url = URL(fileURLWithPath: out)
        try FileManager.default.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
        try svg.write(to: url, atomically: true, encoding: .utf8)
        print("wrote \(out)")
        return 0
    case "import":
        return try importArt(args)
    default:
        print("catart: unknown command \(args[1])")
        return 2
    }
}

MainActor.assumeIsolated {
    do { exit(try runCatart(CommandLine.arguments)) } catch {
        FileHandle.standardError.write(Data("catart: \(error)\n".utf8))
        exit(1)
    }
}
