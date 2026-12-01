import AppKit
import CoreGraphics
import Testing
@testable import CatKit

@MainActor @Suite struct ArtTemplateTests {
    let layout = CatLayout.standard, geo = KeyboardGeometry.make(.ansi)

    @Test func templateHasArtboardEveryLayerPivotAndSwatch() throws {
        let svg = ArtTemplate.svg(layout: layout, geometry: geo)
        #expect(svg.contains(#"width="1000""#) && svg.contains(#"height="860""#) && svg.contains(#"viewBox="0 0 1000 860""#))
        for id in ArtSpec.requiredParts + ArtSpec.pivots { #expect(svg.contains(#"id="\#(id)""#)) }
        for t in PaletteToken.allCases { #expect(svg.contains(ArtPalette.canonical[t]!.hex)) }
        #expect(svg.components(separatedBy: #"class="template-key""#).count - 1 == geo.keys.count)
        _ = try XMLDocument(xmlString: svg) // well-formed
    }

    @Test func placeholderRendersAndPivotsSitWhereTheLayoutSays() throws {
        let svg = PlaceholderArt.svg(layout: layout, geometry: geo)
        let img = try #require(SVGRasterizer.image(svg: svg, pixelSize: CGSize(width: 1000, height: 860)))
        #expect(SVGRasterizer.alphaBounds(img) != nil)
        for id in ArtSpec.requiredParts { #expect(svg.contains(#"id="\#(id)""#)) }
        #expect(svg.contains(#"id="pivot-shoulder-L""#))
        _ = try XMLDocument(xmlString: svg)
    }

    @Test func rasterizerFindsBoundsAndCentroid() throws {
        let svg = ##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100" viewBox="0 0 100 100"><circle cx="30" cy="70" r="5" fill="#000"/></svg>"##
        let img = try #require(SVGRasterizer.image(svg: svg, pixelSize: CGSize(width: 100, height: 100)))
        let c = try #require(SVGRasterizer.alphaCentroid(img))
        #expect(abs(c.x - 30) < 0.6 && abs(c.y - 70) < 0.6) // y-down pixel space
        let b = try #require(SVGRasterizer.alphaBounds(img))
        #expect(abs(b.minX - 25) <= 1 && abs(b.maxY - 75) <= 1)
    }
}
