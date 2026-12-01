import CoreGraphics
import Foundation

/// The imported art: part SVGs recolored for a coat and eye color, rendered at the size the cat is
/// shown, and cached. Images are rendered only when size, scale or theme change, never per frame.
@MainActor
public final class ArtLibrary {
    public let manifest: ArtManifest
    private let partSVGs: [String: String]
    private var cache: [Key: CGImage] = [:]

    private struct Key: Hashable {
        let part: String
        let fur: FurColor
        let eyes: EyeColor
        let pixelsPerUnit: CGFloat
        let flipped: Bool
        let contrast: Bool
    }

    public convenience init(directory: URL) throws {
        let (m, parts) = try ArtImporter.read(from: directory)
        self.init(manifest: m, partSVGs: parts)
    }

    public init(manifest: ArtManifest, partSVGs: [String: String]) {
        self.manifest = manifest
        self.partSVGs = partSVGs
    }

    /// Coats the art can show: palette-only coats always, others once their extra art exists.
    public var availableCoats: [FurColor] {
        FurColor.allCases.filter { coat in
            (ArtSpec.coatRequirements[coat] ?? []).allSatisfy { req in manifest.parts.contains { $0.id.hasPrefix(req) } }
        }
    }

    public var availableAccessories: [Accessory] {
        [.none] + Accessory.allCases.filter { a in a != .none && manifest.parts.contains { $0.id.hasPrefix("acc-\(a.rawValue)") } }
    }

    public var cacheCount: Int { cache.count }

    /// `flipped` renders the image upside down, for layers inside the y-down canvas (which flips
    /// its contents).
    public func image(part: String, theme: CatTheme, pixelsPerUnit: CGFloat, flipped: Bool = false) -> CGImage? {
        guard let p = manifest.part(part), let svg = partSVGs[part] else { return nil }
        let ppu = max((pixelsPerUnit * 4).rounded() / 4, 0.25)
        let key = Key(part: part, fur: theme.fur, eyes: theme.eyes, pixelsPerUnit: ppu, flipped: flipped, contrast: theme.increaseContrast)
        if let hit = cache[key] { return hit }
        let colored = ArtPalette.recolor(svg, to: ArtPalette.values(coat: theme.fur, eyes: theme.eyes, increaseContrast: theme.increaseContrast))
        let size = CGSize(width: (p.frame.width * ppu).rounded(.up), height: (p.frame.height * ppu).rounded(.up))
        guard let img = SVGRasterizer.image(svg: colored, pixelSize: size, flipped: flipped) else { return nil }
        cache[key] = img
        return img
    }

    /// Drops images for other themes and scales (called when the cat's theme or size changes).
    public func purge(keeping theme: CatTheme, pixelsPerUnit: CGFloat) {
        let ppu = max((pixelsPerUnit * 4).rounded() / 4, 0.25)
        cache = cache.filter {
            $0.key.fur == theme.fur && $0.key.eyes == theme.eyes && $0.key.contrast == theme.increaseContrast && $0.key.pixelsPerUnit == ppu
        }
    }
}
