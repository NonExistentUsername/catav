import Foundation

// A mirror of CatKit's `CatTheme` (CatKit/Render/CatTheme.swift): its Codable form, which is what
// 1.0.0 stored in `catav.theme` and what the core reads (`catav_set_theme`), and `.ink`. The
// options' lists and names and the palette come from the core in Task 7.

public enum FurColor: String, Codable, Sendable {
    case ink, smoke, ginger, snow, calico
}

public enum EyeColor: String, Codable, Sendable {
    case gold, green, blue, copper
}

public enum Accessory: String, Codable, Sendable {
    case none, headphones, scarf, bowTie, glasses
}

public enum KeyboardFinish: String, Codable, Sendable {
    case spaceGray, silver, midnight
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
}
