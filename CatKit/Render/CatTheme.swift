import CoreGraphics

public enum FurColor: String, CaseIterable, Codable, Sendable {
    case ink, smoke, ginger, snow, calico
    public var displayName: String {
        switch self {
        case .ink: "Ink"
        case .smoke: "Smoke"
        case .ginger: "Ginger"
        case .snow: "Snow"
        case .calico: "Calico"
        }
    }
}

public enum EyeColor: String, CaseIterable, Codable, Sendable {
    case gold, green, blue, copper
    public var displayName: String { rawValue.capitalized }
}

public enum Accessory: String, CaseIterable, Codable, Sendable {
    case none, headphones, scarf, bowTie, glasses
    public var displayName: String {
        switch self {
        case .none: "None"
        case .headphones: "Headphones"
        case .scarf: "Scarf"
        case .bowTie: "Bow Tie"
        case .glasses: "Glasses"
        }
    }
}

public enum KeyboardFinish: String, CaseIterable, Codable, Sendable {
    case spaceGray, silver, midnight
    public var displayName: String {
        switch self {
        case .spaceGray: "Space Gray"
        case .silver: "Silver"
        case .midnight: "Midnight"
        }
    }
}

/// sRGB color with alpha.
public struct RGBA: Sendable, Equatable {
    public var r, g, b, a: CGFloat

    public init(_ hex: UInt32, _ alpha: CGFloat = 1) {
        r = CGFloat((hex >> 16) & 0xFF) / 255
        g = CGFloat((hex >> 8) & 0xFF) / 255
        b = CGFloat(hex & 0xFF) / 255
        a = alpha
    }

    public init(white: CGFloat, _ alpha: CGFloat) { r = white; g = white; b = white; a = alpha }

    public var cgColor: CGColor {
        CGColor(colorSpace: CGColorSpace(name: CGColorSpace.sRGB)!, components: [r, g, b, a])!
    }
}

/// Every color the renderer uses, resolved from a theme.
public struct CatPalette: Sendable, Equatable {
    public var fur, furShade, rim, earInner, muzzle, stripe, patchA, patchB: RGBA
    public var iris, pupil, glint, lidLine, nose, mouth, mouthInside, tongue, whisker, toe: RGBA
    public var kbBody, kbEdge, kbLip, kbKey, kbKeyEdge, kbLabel, keyDown, keyDownLabel: RGBA
    public var popupFill, popupText, zzz, shadow: RGBA
    public var accessoryMain, accessoryAccent: RGBA
    /// Dark edge on the lower side of forelegs and paws.
    public var armEdge: RGBA
    /// Outline for paws raised over the face/body (must read against fur).
    public var raisedEdge: RGBA
    /// The one interior line kept: the chin over the chest.
    public var chinLine: RGBA
    /// Directional rim light (top-left bright → bottom-right faint) and upper-lid edge.
    public var rimTop: RGBA, rimBottom: RGBA, lidEdge: RGBA
    /// Soft volume: top light and bottom shade overlays on head and body.
    public var volumeLight: RGBA, volumeShade: RGBA
    public var hasMuzzle: Bool
    public var hasStripes: Bool
    public var hasPatches: Bool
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

    /// The theme the art can actually show: a coat or accessory without art falls back to Ink / None.
    /// The saved setting is left alone, so the choice comes back once its art arrives.
    public func resolved(coats: [FurColor], accessories: [Accessory]) -> CatTheme {
        var t = self
        if !coats.contains(t.fur) { t.fur = .ink }
        if !accessories.contains(t.accessory) { t.accessory = .none }
        return t
    }

    public var palette: CatPalette {
        let iris: RGBA = switch eyes {
        case .gold: RGBA(0xE9D85A)
        case .green: RGBA(0x9CCF6A)
        case .blue: RGBA(0x86BDF2)
        case .copper: RGBA(0xDB8F45)
        }
        let boost: CGFloat = increaseContrast ? 2.2 : 1

        var p = CatPalette(
            fur: RGBA(0x1F1F22), furShade: RGBA(0x17171A), rim: RGBA(white: 1, 0.12 * boost),
            earInner: RGBA(0x3B3036), muzzle: RGBA(0x1F1F22), stripe: RGBA(0x1F1F22),
            patchA: RGBA(0x1F1F22), patchB: RGBA(0x1F1F22),
            iris: iris, pupil: RGBA(0x141416), glint: RGBA(0xFFFFFF, 0.95), lidLine: RGBA(0x8E8E93),
            nose: RGBA(0x4A3A40), mouth: RGBA(0x5A5A60), mouthInside: RGBA(0x2A171C), tongue: RGBA(0xE07A86),
            whisker: RGBA(white: 1, 0.38), toe: RGBA(white: 1, 0.18),
            kbBody: RGBA(0x333336), kbEdge: RGBA(white: 1, 0.10), kbLip: RGBA(0x1E1E20), kbKey: RGBA(0x48484B),
            kbKeyEdge: RGBA(white: 0, 0.30), kbLabel: RGBA(0xEBEBF0, 0.7), keyDown: iris, keyDownLabel: RGBA(0x1C1C1E),
            popupFill: iris, popupText: RGBA(0x1C1C1E), zzz: RGBA(white: 1, 0.75), shadow: RGBA(white: 0, 0.22),
            accessoryMain: RGBA(0x2C2C2E), accessoryAccent: iris,
            armEdge: RGBA(0x0B0B0D), raisedEdge: RGBA(white: 1, 0.30), chinLine: RGBA(0x101012),
            rimTop: RGBA(white: 1, 0.32 * boost), rimBottom: RGBA(white: 1, 0.06 * boost), lidEdge: RGBA(white: 1, 0.22),
            volumeLight: RGBA(white: 1, 0.05), volumeShade: RGBA(white: 0, 0.16),
            hasMuzzle: false, hasStripes: false, hasPatches: false)

        switch fur {
        case .ink:
            break
        case .smoke:
            p.fur = RGBA(0x6B6E76); p.furShade = RGBA(0x5C5F66); p.rim = RGBA(white: 1, 0.14 * boost)
            p.armEdge = RGBA(0x4A4D54); p.chinLine = RGBA(0x4A4D54); p.lidEdge = RGBA(white: 1, 0.28); p.raisedEdge = RGBA(white: 1, 0.38)
            p.earInner = RGBA(0x8F7C84); p.nose = RGBA(0x8E6F78); p.mouth = RGBA(0x45474D)
            p.whisker = RGBA(white: 1, 0.55); p.lidLine = RGBA(0x3A3B40); p.toe = RGBA(white: 0, 0.18)
        case .ginger:
            p.fur = RGBA(0xE39A5E); p.furShade = RGBA(0xCF8650); p.rim = RGBA(white: 1, 0.18 * boost)
            p.armEdge = RGBA(0xB06A36); p.chinLine = RGBA(0xB06A36); p.lidEdge = RGBA(0x6B3F2A, 0.6); p.raisedEdge = RGBA(0x9A5A30)
            p.volumeShade = RGBA(white: 0, 0.10)
            p.earInner = RGBA(0xF2B2A6); p.muzzle = RGBA(0xFFF3E6); p.stripe = RGBA(0xC4723C)
            p.nose = RGBA(0xE98C8C); p.mouth = RGBA(0x6B3F2A); p.whisker = RGBA(white: 1, 0.75)
            p.lidLine = RGBA(0x6B3F2A); p.toe = RGBA(0x9A5A30, 0.35); p.hasMuzzle = true; p.hasStripes = true
        case .snow:
            p.fur = RGBA(0xF4F2EF); p.furShade = RGBA(0xE3E0DB); p.rim = RGBA(white: 0, 0.12 * boost)
            p.armEdge = RGBA(0xCEC8C0); p.chinLine = RGBA(0xCEC8C0); p.lidEdge = RGBA(0x6E6E73, 0.6); p.raisedEdge = RGBA(0xBDB5AA)
            p.rimTop = RGBA(white: 0, 0.16 * boost); p.rimBottom = RGBA(white: 0, 0.22 * boost); p.zzz = RGBA(0x8E8E93)
            p.volumeShade = RGBA(white: 0, 0.07)
            p.earInner = RGBA(0xF4B9B4); p.nose = RGBA(0xF0A3A8); p.mouth = RGBA(0x8E8E93)
            p.whisker = RGBA(white: 0, 0.22); p.lidLine = RGBA(0x6E6E73); p.toe = RGBA(white: 0, 0.12)
        case .calico:
            p.fur = RGBA(0xF4F0EA); p.furShade = RGBA(0xE4DED5); p.rim = RGBA(white: 0, 0.10 * boost)
            p.armEdge = RGBA(0xCFC7BB); p.chinLine = RGBA(0xCFC7BB); p.lidEdge = RGBA(0x6E6E73, 0.6); p.raisedEdge = RGBA(0xBDB5AA)
            p.rimTop = RGBA(white: 0, 0.14 * boost); p.rimBottom = RGBA(white: 0, 0.20 * boost); p.zzz = RGBA(0x8E8E93)
            p.volumeShade = RGBA(white: 0, 0.07)
            p.patchA = RGBA(0xE08A4C); p.patchB = RGBA(0x2B2B2E); p.earInner = RGBA(0xF2B2A6)
            p.nose = RGBA(0xEFA0A6); p.mouth = RGBA(0x8E8E93); p.whisker = RGBA(white: 0, 0.22)
            p.lidLine = RGBA(0x6E6E73); p.toe = RGBA(white: 0, 0.12); p.hasPatches = true
        }

        switch keyboard {
        case .spaceGray:
            break
        case .silver:
            p.kbBody = RGBA(0xE2E2E6); p.kbEdge = RGBA(white: 0, 0.08); p.kbLip = RGBA(0xC4C4CA)
            p.kbKey = RGBA(0xFBFBFD); p.kbKeyEdge = RGBA(white: 0, 0.16); p.kbLabel = RGBA(0x6E6E73)
            p.zzz = RGBA(0x8E8E93)
        case .midnight:
            p.kbBody = RGBA(0x1E2533); p.kbEdge = RGBA(white: 1, 0.08); p.kbLip = RGBA(0x141925)
            p.kbKey = RGBA(0x2A3346); p.kbKeyEdge = RGBA(white: 0, 0.4); p.kbLabel = RGBA(0xC7D0E0)
        }

        switch accessory {
        case .scarf: p.accessoryMain = RGBA(0xC8453B); p.accessoryAccent = RGBA(0x9E3029)
        case .bowTie: p.accessoryMain = RGBA(0xC8453B); p.accessoryAccent = RGBA(0x9E3029)
        case .headphones: p.accessoryMain = RGBA(0x3A3A3C); p.accessoryAccent = RGBA(0x1C1C1E)
        case .glasses: p.accessoryMain = RGBA(fur == .ink || fur == .smoke ? 0xD1D1D6 : 0x2C2C2E)
        case .none: break
        }
        return p
    }
}
