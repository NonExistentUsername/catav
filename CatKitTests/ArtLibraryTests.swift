import CoreGraphics
import Testing
@testable import CatKit

@MainActor @Suite struct ArtLibraryTests {
    func lib() -> ArtLibrary { ArtLibrary(manifest: ArtFixture.manifest, partSVGs: ArtFixture.partSVGs) }

    @Test func leanScopeCoatsAndAccessories() {
        #expect(lib().availableCoats == [.ink, .smoke])
        #expect(lib().availableAccessories == [.none])
    }

    @Test func imageSizeFollowsPixelsPerUnit() throws {
        let l = lib(), f = l.manifest.parts.first { $0.id == "head" }!.frame
        let img = try #require(l.image(part: "head", theme: .ink, pixelsPerUnit: 2))
        #expect(abs(CGFloat(img.width) - f.width * 2) <= 1)
    }

    @Test func cacheHitsAndThemeMisses() {
        let l = lib()
        _ = l.image(part: "head", theme: .ink, pixelsPerUnit: 2); _ = l.image(part: "head", theme: .ink, pixelsPerUnit: 2)
        #expect(l.cacheCount == 1)
        _ = l.image(part: "head", theme: CatTheme(fur: .smoke), pixelsPerUnit: 2)
        #expect(l.cacheCount == 2)
    }

    // Beyond the brief: the recolor reaches the pixels, and add-on art unlocks its coat/accessory.
    @Test func smokeRecolorsFurPixels() throws {
        let l = lib()
        let ink = try #require(l.image(part: "body-sleep", theme: .ink, pixelsPerUnit: 1))
        let smoke = try #require(l.image(part: "body-sleep", theme: CatTheme(fur: .smoke), pixelsPerUnit: 1))
        #expect(centerRGB(ink) != centerRGB(smoke))
        #expect(abs(Int(centerRGB(smoke).r) - 0x5C) <= 3) // furShadow for Smoke
    }

    @Test func addOnArtUnlocksCoatsAndAccessories() {
        var m = ArtFixture.manifest
        m.parts.append(ArtPart(id: "marks-ginger-head", frame: CGRect(x: 0, y: 0, width: 1, height: 1), z: 99))
        m.parts.append(ArtPart(id: "acc-scarf", frame: CGRect(x: 0, y: 0, width: 1, height: 1), z: 100))
        let l = ArtLibrary(manifest: m, partSVGs: ArtFixture.partSVGs)
        #expect(l.availableCoats == [.ink, .smoke, .ginger])
        #expect(l.availableAccessories == [.none, .scarf])
    }

    private func centerRGB(_ img: CGImage) -> (r: UInt8, g: UInt8, b: UInt8) {
        var px = [UInt8](repeating: 0, count: 4)
        let ctx = CGContext(data: &px, width: 1, height: 1, bitsPerComponent: 8, bytesPerRow: 4,
                            space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
        ctx.draw(img, in: CGRect(x: -CGFloat(img.width) / 2 + 0.5, y: -CGFloat(img.height) / 2 + 0.5, width: CGFloat(img.width), height: CGFloat(img.height)))
        return (px[0], px[1], px[2])
    }

    @Test func hiddenCoatFallsBackToInk() {          // Review Focus 5
        let saved = CatTheme(fur: .snow, eyes: .blue, accessory: .scarf, keyboard: .silver)
        let r = saved.resolved(coats: [.ink, .smoke], accessories: [.none])
        #expect(r.fur == .ink && r.accessory == .none && r.eyes == .blue && r.keyboard == .silver)
        #expect(CatTheme(fur: .smoke).resolved(coats: [.ink, .smoke], accessories: [.none]).fur == .smoke)
    }

    @Test func increaseContrastBrightensTheRimOnly() {  // I8
        let a = ArtPalette.values(coat: .ink, eyes: .gold), b = ArtPalette.values(coat: .ink, eyes: .gold, increaseContrast: true)
        for t in PaletteToken.allCases where t != .furRim { #expect(a[t] == b[t]) }
        #expect(b[.furRim]!.r > a[.furRim]!.r + 0.1)
        let snow = ArtPalette.values(coat: .snow, eyes: .gold, increaseContrast: true)[.furRim]!
        #expect(snow.r < ArtPalette.values(coat: .snow, eyes: .gold)[.furRim]!.r) // white cat: rim gets darker
        let l = lib()
        let x = l.image(part: "tail-1", theme: .ink, pixelsPerUnit: 2)
        let y = l.image(part: "tail-1", theme: CatTheme(increaseContrast: true), pixelsPerUnit: 2)
        #expect(x !== y && l.cacheCount == 2)
    }
}
