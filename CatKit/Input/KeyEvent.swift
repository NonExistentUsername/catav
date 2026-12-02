import Foundation

public struct ModifierSet: OptionSet, Sendable, Hashable {
    public let rawValue: UInt8
    public init(rawValue: UInt8) { self.rawValue = rawValue }

    public static let shift = ModifierSet(rawValue: 1 << 0)
    public static let control = ModifierSet(rawValue: 1 << 1)
    public static let option = ModifierSet(rawValue: 1 << 2)
    public static let command = ModifierSet(rawValue: 1 << 3)
    public static let function = ModifierSet(rawValue: 1 << 4)
    /// Caps Lock is on (a lock, not a held key).
    public static let capsLock = ModifierSet(rawValue: 1 << 5)
}

/// One keyboard event as the cat sees it. `characters` is only ever held in memory for the
/// current event (for the key pop-up); it is never stored or logged.
public struct KeyEvent: Sendable, Equatable {
    public enum Kind: Sendable, Equatable {
        case down, up
        case flagsChanged(isDown: Bool)
    }

    public var kind: Kind
    public var code: KeyCode
    public var isRepeat: Bool
    public var characters: String
    public var modifiers: ModifierSet
    public var time: TimeInterval

    public init(kind: Kind, code: KeyCode, isRepeat: Bool = false, characters: String = "",
                modifiers: ModifierSet = [], time: TimeInterval) {
        self.kind = kind
        self.code = code
        self.isRepeat = isRepeat
        self.characters = characters
        self.modifiers = modifiers
        self.time = time
    }

    /// True for a key press that types visible text (letters, digits, punctuation, space).
    public var producesCharacter: Bool {
        guard kind == .down, !modifiers.contains(.command), !modifiers.contains(.control),
              let scalar = characters.unicodeScalars.first else { return false }
        let v = scalar.value
        if v < 0x20 || v == 0x7F { return false }          // control characters, Return, Delete
        if (0xF700...0xF8FF).contains(v) { return false }  // AppKit function-key range (arrows, F-keys)
        return true
    }
}
