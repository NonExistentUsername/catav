import AppKit
import CoreGraphics
import Foundation
import Testing
@testable import CatKit

@MainActor @Suite struct ArtImporterTests {
    let layout = CatLayout.standard, geo = KeyboardGeometry.make(.ansi)
    var placeholder: String { ArtFixture.svg }

    @Test func placeholderImportsCleanly() throws {
        let r = ArtFixture.imported
        #expect(r.problems.isEmpty, "\(r.problems)")
        let m = try #require(r.manifest)
        for id in ArtSpec.requiredParts { #expect(m.has(id) && r.partSVGs[id] != nil) }
        #expect(m.pivots["pivot-shoulder-L"]!.distance(to: layout.shoulderL) < 0.5)
    }

    @Test func reportsEveryProblemAtOnce() {
        var svg = placeholder.replacingOccurrences(of: #"id="ear-L""#, with: #"id="Ear L""#)
        svg = svg.replacingOccurrences(of: #"id="pivot-elbow-R""#, with: #"id="x-elbow""#)
        svg = svg.replacingOccurrences(of: "</svg>", with: #"<filter id="f"><feGaussianBlur stdDeviation="2"/></filter></svg>"#)
        let p = ArtImporter.run(svg: svg).problems
        #expect(p.contains(.missingPart("ear-L")) && p.contains(.missingPivot("pivot-elbow-R")))
        #expect(p.contains { if case .forbidden(element: "filter", _) = $0 { true } else { false } })
        #expect(p.contains(.unknownID("Ear L", suggestion: "ear-L")))
    }

    @Test func pivotUnderTransformedGroup() throws {   // Review Focus 1
        var svg = placeholder
        let r = try #require(svg.range(of: #"<circle id="pivot-head"[^>]*/>"#, options: .regularExpression))
        svg.replaceSubrange(r, with: #"<g transform="translate(50 0)">"# + svg[r] + "</g>")
        let m = try #require(ArtImporter.run(svg: svg).manifest)
        #expect(abs(m.pivots["pivot-head"]!.x - (layout.headPivot.x + 10)) < 0.5) // 50 px / 5
    }

    @Test func partKeepsSharedGradient() throws {      // Review Focus 2
        let r = ArtFixture.imported
        let part = try #require(r.partSVGs["head"])
        #expect(part.contains("<defs") && part.contains("url(#"))
        #expect(SVGRasterizer.image(svg: part, pixelSize: CGSize(width: 200, height: 200)).flatMap { SVGRasterizer.alphaBounds($0) } != nil)
    }

    @Test func offPaletteColorOnFurIsRejected() {
        let svg = placeholder.replacingOccurrences(of: ArtPalette.canonical[.furBase]!.hex, with: "#202024")
        #expect(ArtImporter.run(svg: svg).problems.contains { if case .offPalette = $0 { true } else { false } })
    }

    @Test func bundleRoundTrips() throws {
        let r = ArtFixture.imported
        let dir = FileManager.default.temporaryDirectory.appending(path: UUID().uuidString)
        try ArtImporter.write(manifest: r.manifest!, partSVGs: r.partSVGs, to: dir)
        let (m, parts) = try ArtImporter.read(from: dir)
        #expect(m == r.manifest! && parts.count == r.partSVGs.count)
    }

    // Beyond the brief: design tools put ids on inner layers and wrap everything in a root group.
    @Test func innerIDsAndWrapperGroupsAreNotProblems() throws {
        var svg = placeholder.replacingOccurrences(of: #"<g id="head" transform="scale(5)">"#,
                                                    with: #"<g id="head" transform="scale(5)"><g id="Ellipse 3"></g>"#)
        svg = svg.replacingOccurrences(of: #"<g id="tail-1""#, with: #"<g id="Catav root"><g id="tail-1""#)
            .replacingOccurrences(of: "<g id=\"template-palette\"", with: "</g><g id=\"template-palette\"")
        let r = ArtImporter.run(svg: svg)
        #expect(r.problems.isEmpty, "\(r.problems)")
    }

    @Test func layoutComesFromThePivots() throws {
        let m = try #require(ArtFixture.imported.manifest)
        let l = CatLayout(art: m)
        #expect(l.shoulderL.distance(to: layout.shoulderL) < 0.5 && l.eyeR.distance(to: layout.eyeR) < 0.5)
        #expect(l.restPawR.distance(to: layout.restPawR) < 0.5 && l.mouth.distance(to: layout.mouth) < 0.5)
    }
}
