import CoreGraphics
import Foundation
import ImageIO
import Testing
@testable import CatKit

// KeyboardTablesTests' and PreviewTests' fixtures: CatKit's keyboard tables, a preview's skip, its
// demo keys and its portraits (`ShellFixtureRecorder`).

extension ShellFixtureRecorder {
    @Test func keyboardTablesTests() throws {
        var keys: [String: [KeyboardTablesTests.Key]] = [:]
        for (name, layout) in [("ansi", CatKit.PhysicalLayout.ansi), ("iso", .iso), ("jis", .jis)] {
            keys[name] = CatKit.KeyboardGeometry.make(layout).keys.map { .init($0) }
        }
        try FixtureRecorder.write(keys, "KeyboardTablesTests.keysMatchCatKit")
        try FixtureRecorder.write(Dictionary(uniqueKeysWithValues: CatKit.USKeyLabels.labels.map { (String($0.key), $0.value) }),
                  "KeyboardTablesTests.usLabelsMatchCatKit")
    }

    @MainActor @Test func previewTests() throws {
        let skip = try #require(CatKit.SleepModule().previews.first { $0.id == "wake" }?.skip)
        try FixtureRecorder.write(["skip": skip], "PreviewTests.liveSkipContinuesFromTheSkippedTime")

        let characters = Array("aZ09 \n\t-=[];',./\\`€éЙ🐈" + "\r\n")
        try FixtureRecorder.write(characters.map { PreviewTests.DemoKey(character: String($0), code: CatKit.DemoKeys.code(for: $0)) },
                  "PreviewTests.demoTypingPressesDemoKeys")

        // The Ink portrait at 88 and 104 px, as the test reads it (`Pixels`: sRGB, premultiplied),
        // as a PNG that reads back as exactly those pixels.
        for px in [88, 104] as [CGFloat] {
            let old = Pixels(try #require(CatKit.CatView.portrait(theme: .ink, pixels: px)))
            let file = "PreviewTests.portraitMatchesCatKit.\(Int(px)).png"
            try FixtureRecorder.write(try Self.png(old), to: file)
            let back = Pixels(try #require(try PreviewTests.png(file)))
            #expect(back.width == old.width && back.height == old.height)
            #expect(back.data == old.data, "\(file) reads back as CatKit's pixels")
        }
    }

    static func png(_ p: Pixels) throws -> Data {
        let provider = try #require(CGDataProvider(data: Data(p.data) as CFData))
        let image = try #require(CGImage(width: p.width, height: p.height, bitsPerComponent: 8, bitsPerPixel: 32, bytesPerRow: p.width * 4,
                                         space: CGColorSpace(name: CGColorSpace.sRGB)!,
                                         bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.premultipliedLast.rawValue),
                                         provider: provider, decode: nil, shouldInterpolate: false, intent: .defaultIntent))
        let out = NSMutableData()
        let destination = try #require(CGImageDestinationCreateWithData(out as CFMutableData, "public.png" as CFString, 1, nil))
        CGImageDestinationAddImage(destination, image, nil)
        try #require(CGImageDestinationFinalize(destination))
        return out as Data
    }
}

extension KeyboardTablesTests.Key {
    init(_ k: CatKit.KeyCap) {
        let role = switch k.role {
        case .character: "character"
        case .space: "space"
        case .special: "special"
        case .modifier(let kind, let side): "modifier:\(kind):\(side)"
        }
        (code, self.role, symbol) = (k.code, role, k.symbol)
    }
}
