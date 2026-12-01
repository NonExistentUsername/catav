import CoreGraphics
import Foundation

/// Named swatches the illustrator must use for every color that changes with coat or eye color.
public enum PaletteToken: String, CaseIterable, Sendable {
    case furBase, furLight, furShadow, furRim, iris, irisDark, nose, earInner, whisker, mouthLine, eyeLine, toeCrease
}

public enum ArtPalette {
    /// The template's swatches: the Ink coat with gold eyes. Every value is distinct, so a color in
    /// the SVG identifies exactly one token.
    public static let canonical: [PaletteToken: RGBA] = values(coat: .ink, eyes: .gold)

    /// Token colors for a coat and eye color. Coats that need extra art (Snow, Ginger, Calico) are
    /// defined now so each add-on only needs its drawing.
    public static func values(coat: FurColor, eyes: EyeColor, increaseContrast: Bool = false) -> [PaletteToken: RGBA] {
        let iris: RGBA = switch eyes {
        case .gold: RGBA(0xE9D85A)
        case .green: RGBA(0x9CCF6A)
        case .blue: RGBA(0x86BDF2)
        case .copper: RGBA(0xDB8F45)
        }
        var v: [PaletteToken: RGBA] = [.iris: iris, .irisDark: iris.darkened(0.25)]
        let coatValues: [PaletteToken: UInt32] = switch coat {
        case .ink:
            [.furBase: 0x1E1E21, .furLight: 0x2B2A30, .furShadow: 0x141417, .furRim: 0x6E6884, .nose: 0x4A3A40,
             .earInner: 0x3B3036, .whisker: 0xC9C6D3, .mouthLine: 0x5A5A60, .eyeLine: 0x8E8E93, .toeCrease: 0x0B0B0D]
        case .smoke:
            [.furBase: 0x6B6E76, .furLight: 0x7F828A, .furShadow: 0x5C5F66, .furRim: 0x9DA0AA, .nose: 0x8E6F78,
             .earInner: 0x8F7C84, .whisker: 0xE2E3E7, .mouthLine: 0x45474D, .eyeLine: 0x3A3B40, .toeCrease: 0x4A4D54]
        case .ginger:
            [.furBase: 0xE39A5E, .furLight: 0xEDB07C, .furShadow: 0xCF8650, .furRim: 0xF6D2B0, .nose: 0xE98C8C,
             .earInner: 0xF2B2A6, .whisker: 0xFFF6EE, .mouthLine: 0x6B3F2A, .eyeLine: 0x6B3F2B, .toeCrease: 0x9A5A30]
        case .snow:
            [.furBase: 0xF4F2EF, .furLight: 0xFBFAF8, .furShadow: 0xE3E0DB, .furRim: 0xCEC8C0, .nose: 0xF0A3A8,
             .earInner: 0xF4B9B4, .whisker: 0xA9A6A0, .mouthLine: 0x8E8E93, .eyeLine: 0x6E6E73, .toeCrease: 0xCEC8C1]
        case .calico:
            [.furBase: 0xF4F0EA, .furLight: 0xFBF8F4, .furShadow: 0xE4DED5, .furRim: 0xCFC7BB, .nose: 0xEFA0A6,
             .earInner: 0xF2B2A6, .whisker: 0xA9A6A0, .mouthLine: 0x8E8E93, .eyeLine: 0x6E6E73, .toeCrease: 0xCFC7BC]
        }
        for (k, hex) in coatValues { v[k] = RGBA(hex) }
        if increaseContrast, let rim = v[.furRim], let base = v[.furBase] {
            // Push the rim light further from the fur (lighter on dark coats, darker on white ones).
            func push(_ a: CGFloat, _ b: CGFloat) -> CGFloat { min(max(a + (a - b) * 0.8, 0), 1) }
            var r = rim
            r.r = push(rim.r, base.r); r.g = push(rim.g, base.g); r.b = push(rim.b, base.b)
            v[.furRim] = r
        }
        return v
    }

    nonisolated(unsafe) private static let colorPattern = try! NSRegularExpression(
        pattern: #"((?:fill|stroke|stop-color)\s*(?:=\s*["']|:\s*))(#[0-9a-fA-F]{6})\b"#)

    /// Replaces each token's canonical hex with its new value, in one pass (a swap never chains into
    /// another token). Only `fill`, `stroke` and `stop-color` values change, as attributes or in `style`.
    public static func recolor(_ svg: String, to values: [PaletteToken: RGBA]) -> String {
        var map: [String: String] = [:]
        for (token, value) in values { if let c = canonical[token] { map[c.hex] = value.hex } }
        let ns = svg as NSString
        var out = ""
        var last = 0
        for m in colorPattern.matches(in: svg, range: NSRange(location: 0, length: ns.length)) {
            let hexRange = m.range(at: 2)
            out += ns.substring(with: NSRange(location: last, length: hexRange.location - last))
            let hex = ns.substring(with: hexRange).uppercased()
            out += map[hex] ?? ns.substring(with: hexRange)
            last = hexRange.location + hexRange.length
        }
        out += ns.substring(from: last)
        return out
    }
}

extension RGBA {
    /// Uppercase `#RRGGBB` (alpha ignored).
    public var hex: String {
        func c(_ v: CGFloat) -> Int { Int((min(max(v, 0), 1) * 255).rounded()) }
        return String(format: "#%02X%02X%02X", c(r), c(g), c(b))
    }

    func darkened(_ amount: CGFloat) -> RGBA {
        var x = self
        x.r *= 1 - amount; x.g *= 1 - amount; x.b *= 1 - amount
        return x
    }
}
