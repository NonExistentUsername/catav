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

    // MARK: Final-review fixes

    private func geometryProblems(_ svg: String) -> [ArtProblem] {
        ArtImporter.run(svg: svg).problems.filter { if case .geometry = $0 { true } else { false } }
    }

    @Test func mirroredSidesAreReported() {          // C1/I7: -L must be the picture's left
        let svg = placeholder.replacingOccurrences(of: #"id="ear-L""#, with: #"id="ear-TMP""#)
            .replacingOccurrences(of: #"id="ear-R""#, with: #"id="ear-L""#)
            .replacingOccurrences(of: #"id="ear-TMP""#, with: #"id="ear-R""#)
        #expect(!geometryProblems(svg).isEmpty)
    }

    @Test func pawDrawnAwayFromTheWristIsReported() { // I7: paws attach at pivot-wrist
        let svg = placeholder.replacingOccurrences(of: #"<g id="paw-flat-L" transform="scale(5)">"#,
                                                   with: #"<g id="paw-flat-L" transform="translate(0 -175) scale(5)">"#)
        #expect(!geometryProblems(svg).isEmpty)
    }

    @Test func placeholderPassesTheGeometryChecks() {
        #expect(geometryProblems(placeholder).isEmpty)
    }

    @Test func nestedPartsAndPivotsPassThePaletteCheck() throws { // I4
        var svg = placeholder
        let pupil = try #require(svg.range(of: #"<g id="eye-L-pupil" transform="scale\(5\)">.*?</g>"#, options: .regularExpression))
        let inner = String(svg[pupil]).replacingOccurrences(of: #"<g id="eye-L-pupil" transform="scale(5)">"#, with: #"<g id="eye-L-pupil">"#)
        svg.removeSubrange(pupil)
        svg = svg.replacingOccurrences(of: #"<g id="head" transform="scale(5)">"#, with: #"<g id="head" transform="scale(5)">"# + inner)
        let wrist = try #require(svg.range(of: #"<circle id="pivot-wrist-L"[^>]*/>"#, options: .regularExpression))
        let circle = String(svg[wrist])
        svg.removeSubrange(wrist)
        svg = svg.replacingOccurrences(of: #"<g id="forearm-L" transform="scale(5)">"#,
                                       with: #"<g id="forearm-L" transform="scale(5)"><g transform="scale(0.2)">"# + circle + "</g>")
        let r = ArtImporter.run(svg: svg)
        #expect(r.problems.isEmpty, "\(r.problems)")
        #expect(r.manifest.map { $0.pivots["pivot-wrist-L"]!.distance(to: ArtFixture.manifest.pivots["pivot-wrist-L"]!) < 0.3 } == true)
    }

    @Test func yawnHeadMayUseMouthColors() {          // I4
        let svg = placeholder.replacingOccurrences(of: #"<g id="head-yawn" transform="scale(5)">"#,
            with: ##"<g id="head-yawn" transform="scale(5)"><ellipse cx="100" cy="80" rx="4" ry="3" fill="#E07A86"/>"##)
        let r = ArtImporter.run(svg: svg)
        #expect(r.problems.isEmpty, "\(r.problems)")
    }

    @Test func rgbColorsAreNormalizedAndStillRecolor() throws { // I5
        let shadow = ArtPalette.canonical[.furShadow]!.hex
        let svg = placeholder.replacingOccurrences(of: shadow, with: "rgb(20, 20, 23)")
        let r = ArtImporter.run(svg: svg)
        #expect(r.problems.isEmpty, "\(r.problems)")
        let part = try #require(r.partSVGs["body-sleep"])
        #expect(part.contains(shadow) && !part.contains("rgb("))
    }

    @Test func cssClassColorsAreInlinedAndChecked() throws { // I5
        let bad = placeholder.replacingOccurrences(of: "<defs>", with: "<style>.odd{fill:#202024}</style><defs>")
            .replacingOccurrences(of: #"<g id="body-sleep" transform="scale(5)"><ellipse"#, with: #"<g id="body-sleep" transform="scale(5)"><ellipse class="odd""#)
        #expect(ArtImporter.run(svg: bad).problems.contains(.offPalette(color: "#202024", part: "body-sleep")))
        let ok = placeholder.replacingOccurrences(of: "<defs>", with: "<style>.fur { fill: #1E1E21; }</style><defs>")
            .replacingOccurrences(of: #"<g id="body-sleep" transform="scale(5)"><ellipse"#, with: #"<g id="body-sleep" transform="scale(5)"><ellipse class="fur""#)
        let r = ArtImporter.run(svg: ok)
        #expect(r.problems.isEmpty, "\(r.problems)")
        let part = try #require(r.partSVGs["body-sleep"])
        #expect(!part.contains("<style") && part.contains("#1E1E21"))
    }

    @Test func irisAndLidsAreChecked() {               // I5
        let svg = placeholder.replacingOccurrences(of: #"<g id="eye-L-iris" transform="scale(5)">"#,
            with: ##"<g id="eye-L-iris" transform="scale(5)"><ellipse cx="87" cy="63" rx="1" ry="1" fill="#123456"/>"##)
        #expect(ArtImporter.run(svg: svg).problems.contains(.offPalette(color: "#123456", part: "eye-L-iris")))
    }

    @Test func importOutputNeverDeletesForeignFolders() throws { // I6
        let fm = FileManager.default
        let foreign = fm.temporaryDirectory.appending(path: UUID().uuidString)
        try fm.createDirectory(at: foreign, withIntermediateDirectories: true)
        try "keep".write(to: foreign.appending(path: "important.txt"), atomically: true, encoding: .utf8)
        #expect(throws: (any Error).self) { try ArtImporter.prepareOutput(foreign) }
        #expect(fm.fileExists(atPath: foreign.appending(path: "important.txt").path))

        let bundle = fm.temporaryDirectory.appending(path: UUID().uuidString)
        try ArtImporter.write(manifest: ArtFixture.manifest, partSVGs: ArtFixture.partSVGs, to: bundle)
        try "readme".write(to: bundle.appending(path: "README.md"), atomically: true, encoding: .utf8)
        try ArtImporter.prepareOutput(bundle)
        #expect(!fm.fileExists(atPath: bundle.appending(path: "parts").path))
        #expect(!fm.fileExists(atPath: bundle.appending(path: "manifest.json").path))
        #expect(fm.fileExists(atPath: bundle.appending(path: "README.md").path))
        try ArtImporter.prepareOutput(fm.temporaryDirectory.appending(path: UUID().uuidString)) // missing dir: fine
    }
}
