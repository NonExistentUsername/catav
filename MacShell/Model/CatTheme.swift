import CoreGraphics
import Foundation

// A mirror of CatKit's `CatTheme` (CatKit/Render/CatTheme.swift): its Codable form, which is what
// 1.0.0 stored in `catav.theme` and what the core reads (`catav_set_theme`), and `.ink`. The
// options' order and names (`allCases`, `displayName`) and the palette's swatch colors come from
// the core (`catav_theme_options_json`, `catav_theme_palette_json`).

public enum FurColor: String, CaseIterable, Codable, Sendable {
    case ink, smoke, ginger, snow, calico
    /// In Settings' order.
    public static var allCases: [FurColor] { ThemeOptions.standard.fur.compactMap { FurColor(rawValue: $0.raw) } }
    public var displayName: String { ThemeOptions.name(rawValue, in: ThemeOptions.standard.fur) }
}

public enum EyeColor: String, CaseIterable, Codable, Sendable {
    case gold, green, blue, copper
    /// In Settings' order.
    public static var allCases: [EyeColor] { ThemeOptions.standard.eyes.compactMap { EyeColor(rawValue: $0.raw) } }
    public var displayName: String { ThemeOptions.name(rawValue, in: ThemeOptions.standard.eyes) }
}

public enum Accessory: String, CaseIterable, Codable, Sendable {
    case none, headphones, scarf, bowTie, glasses
    /// In Settings' order.
    public static var allCases: [Accessory] { ThemeOptions.standard.accessory.compactMap { Accessory(rawValue: $0.raw) } }
    public var displayName: String { ThemeOptions.name(rawValue, in: ThemeOptions.standard.accessory) }
}

public enum KeyboardFinish: String, CaseIterable, Codable, Sendable {
    case spaceGray, silver, midnight
    /// In Settings' order.
    public static var allCases: [KeyboardFinish] { ThemeOptions.standard.keyboard.compactMap { KeyboardFinish(rawValue: $0.raw) } }
    public var displayName: String { ThemeOptions.name(rawValue, in: ThemeOptions.standard.keyboard) }
}

public struct CatTheme: Sendable, Equatable, Codable {
    public var fur: FurColor
    public var eyes: EyeColor
    public var accessory: Accessory
    public var keyboard: KeyboardFinish
    public var increaseContrast: Bool

    public init(fur: FurColor = .ink, eyes: EyeColor = .gold, accessory: Accessory = .none,
                keyboard: KeyboardFinish = .spaceGray, increaseContrast: Bool = false) {
        self.fur = fur
        self.eyes = eyes
        self.accessory = accessory
        self.keyboard = keyboard
        self.increaseContrast = increaseContrast
    }

    /// The default "Ink" cat: black fur, gold eyes, space-gray keyboard.
    public static let ink = CatTheme()

    /// The colors this look resolves to, as Settings' swatches show them (clear if the core
    /// can't read the theme, which every case of the options can't cause).
    public var palette: CatPalette { CoreQuery.palette(self) ?? .clear }
}

/// sRGB color with alpha (a mirror of CatKit's `RGBA`): straight-alpha components, 0…1.
public struct RGBA: Sendable, Equatable, Decodable {
    public var r, g, b, a: CGFloat

    public init(r: CGFloat, g: CGFloat, b: CGFloat, a: CGFloat) {
        self.r = r
        self.g = g
        self.b = b
        self.a = a
    }

    public var cgColor: CGColor { CGColor(srgbRed: r, green: g, blue: b, alpha: a) }
}

/// The colors of a look that Settings shows (the part of CatKit's `CatPalette` the app reads):
/// the fur and a calico's patches, the irises and the keyboard's body.
public struct CatPalette: Sendable, Equatable, Decodable {
    public var fur: RGBA
    public var patchA: RGBA
    public var patchB: RGBA
    public var iris: RGBA
    public var kbBody: RGBA

    static let clear: CatPalette = {
        let none = RGBA(r: 0, g: 0, b: 0, a: 0)
        return CatPalette(fur: none, patchA: none, patchB: none, iris: none, kbBody: none)
    }()
}

/// Every look option as the core lists it, in Settings' order: the `Theme` JSON's raw value and
/// the name Settings shows.
struct ThemeOptions: Decodable, Sendable {
    struct Option: Decodable, Sendable {
        let raw: String
        let name: String
    }

    let fur: [Option]
    let eyes: [Option]
    let accessory: [Option]
    let keyboard: [Option]

    /// The core's options, read once. None if they can't be read (the tests read them).
    static let standard = CoreQuery.themeOptions() ?? ThemeOptions(fur: [], eyes: [], accessory: [], keyboard: [])

    /// The name of `raw` among `options`; the raw value for one the core doesn't list.
    static func name(_ raw: String, in options: [Option]) -> String {
        options.first { $0.raw == raw }?.name ?? raw
    }
}
