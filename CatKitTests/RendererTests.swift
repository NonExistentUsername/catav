import AppKit
import CoreGraphics
import Testing
@testable import CatKit

@MainActor
@Suite struct RendererTests {
    let geometry = KeyboardGeometry.make(.ansi)

    func makeView(theme: CatTheme = .ink) -> CatView {
        let v = CatView(geometry: geometry, theme: theme, config: BrainConfig(), clock: .manual)
        v.frame = CGRect(x: 0, y: 0, width: 200, height: 172)
        v.layoutSubtreeIfNeeded()
        return v
    }

    /// Fraction of pixels whose RGB is within `tol` of `hex`, and the opaque fraction.
    func stats(_ image: CGImage, near hex: UInt32, tol: Int = 6) -> (near: Double, opaque: Double) {
        let w = image.width, h = image.height
        var data = [UInt8](repeating: 0, count: w * h * 4)
        let ctx = CGContext(data: &data, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w * 4,
                            space: CGColorSpace(name: CGColorSpace.sRGB)!,
                            bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
        ctx.draw(image, in: CGRect(x: 0, y: 0, width: w, height: h))
        let (r0, g0, b0) = (Int((hex >> 16) & 0xFF), Int((hex >> 8) & 0xFF), Int(hex & 0xFF))
        var near = 0, opaque = 0
        for i in stride(from: 0, to: data.count, by: 4) where data[i + 3] > 250 {
            opaque += 1
            if abs(Int(data[i]) - r0) <= tol, abs(Int(data[i + 1]) - g0) <= tol, abs(Int(data[i + 2]) - b0) <= tol { near += 1 }
        }
        let total = Double(w * h)
        return (Double(near) / total, Double(opaque) / total)
    }

    @Test func rendererBuildsAllKeyLayers() {
        let r = CatRenderer(geometry: geometry, theme: .ink, layout: .standard)
        #expect(r.keyLayerCount == geometry.keys.count)
    }

    @Test func snapshotIsNotBlank() throws {
        let v = makeView()
        v.advance(by: 0.5, fps: 60)
        let img = try #require(v.snapshot(scale: 2))
        let s = stats(img, near: 0x1F1F22)
        #expect(s.opaque > 0.05)
        #expect(s.near > 0.01)
    }

    @Test func burstOfKeysAllLightUp() {
        let v = makeView()
        v.advance(by: 0.3, fps: 120)
        let codes: [KeyCode] = [.h, .e, .l, .o, .w, .r, .d, .a, .s, .k]
        var seen = Set<KeyCode>()
        for code in codes {
            v.handle(KeyEvent(kind: .down, code: code, characters: "x", time: 0))
            for _ in 0..<2 { v.advance(by: 1.0 / 120, fps: 120); seen.formUnion(v.renderer.downKeys) }
        }
        for _ in 0..<30 { v.advance(by: 1.0 / 120, fps: 120); seen.formUnion(v.renderer.downKeys) }
        #expect(seen.isSuperset(of: Set(codes)))
    }

    @Test func themeChangeRecolorsFur() throws {
        let ink = makeView()
        ink.advance(by: 0.5, fps: 60)
        let inkDark = stats(try #require(ink.snapshot(scale: 2)), near: 0x1F1F22).near
        let v = makeView()
        v.theme = CatTheme(fur: .ginger)
        v.advance(by: 0.5, fps: 60)
        let img = try #require(v.snapshot(scale: 2))
        // The keyboard lip is near-black in both; the fur itself must no longer be ink.
        #expect(stats(img, near: 0x1F1F22).near < inkDark * 0.35)
        #expect(stats(img, near: 0xE39A5E, tol: 10).near > 0.01)
    }

    @Test func illustratedRendersNonEmpty() throws {
        let art = ArtLibrary(manifest: ArtFixture.manifest, partSVGs: ArtFixture.partSVGs)
        let v = CatView(geometry: geometry, theme: .ink, config: BrainConfig(), clock: .manual, art: art)
        v.frame = CGRect(x: 0, y: 0, width: 200, height: 172)
        v.layoutSubtreeIfNeeded()
        #expect(v.renderer.illustrated != nil)
        let img = try #require(v.snapshot(scale: 2))
        let s = stats(img, near: 0x1E1E21, tol: 10)
        #expect(s.opaque > 0.1 && s.near > 0.01)
    }
}
