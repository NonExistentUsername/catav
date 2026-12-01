import CoreGraphics
@testable import CatKit

/// The placeholder art, imported once per test run (importing renders every part, which is slow).
@MainActor
enum ArtFixture {
    static let svg = PlaceholderArt.svg(layout: .standard, geometry: .make(.ansi))
    static let imported = ArtImporter.run(svg: svg)
    static var manifest: ArtManifest { imported.manifest! }
    static var partSVGs: [String: String] { imported.partSVGs }
}
