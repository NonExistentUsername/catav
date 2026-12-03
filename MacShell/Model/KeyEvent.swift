import Foundation

// Mirrors of CatKit's `ModifierSet`, `KeyEvent`, `KeyCode`, `PhysicalLayout` and
// `KeyboardGeometry` (CatKit/Input/KeyEvent.swift, CatKit/Keyboard/KeyCode.swift and
// KeyboardGeometry.swift), by the same names, for the Mac app on the Rust core. A key crosses the
// C ABI as a `CatavKeyEvent` (its characters apart, for the key pop-up only).

/// The bits are the core's (`catav.h`'s `CatavKeyEvent.modifiers`).
public struct ModifierSet: OptionSet, Sendable, Hashable, Encodable {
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
/// current event (for the key pop-up); it is never stored or logged, and the event's
/// descriptions leave it out.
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

/// Typed text never shows in a print, a log, a test failure or a `dump`.
extension KeyEvent: CustomStringConvertible, CustomDebugStringConvertible, CustomReflectable {
    public var description: String {
        "KeyEvent(kind: \(kind), code: \(code), isRepeat: \(isRepeat), characters: <redacted>, "
            + "modifiers: \(modifiers.rawValue), time: \(time))"
    }

    public var debugDescription: String { description }

    public var customMirror: Mirror {
        Mirror(self, children: ["kind": kind, "code": code, "isRepeat": isRepeat, "modifiers": modifiers, "time": time])
    }
}

/// A macOS virtual key code (the physical key, independent of the input source).
public typealias KeyCode = UInt16

/// Named virtual key codes. Values equal Carbon's `kVK_*` constants.
public extension KeyCode {
    static let a: KeyCode = 0x00, s: KeyCode = 0x01, d: KeyCode = 0x02, f: KeyCode = 0x03
    static let h: KeyCode = 0x04, g: KeyCode = 0x05, z: KeyCode = 0x06, x: KeyCode = 0x07
    static let c: KeyCode = 0x08, v: KeyCode = 0x09, isoSection: KeyCode = 0x0A, b: KeyCode = 0x0B
    static let q: KeyCode = 0x0C, w: KeyCode = 0x0D, e: KeyCode = 0x0E, r: KeyCode = 0x0F
    static let y: KeyCode = 0x10, t: KeyCode = 0x11
    static let one: KeyCode = 0x12, two: KeyCode = 0x13, three: KeyCode = 0x14, four: KeyCode = 0x15
    static let six: KeyCode = 0x16, five: KeyCode = 0x17, equal: KeyCode = 0x18, nine: KeyCode = 0x19
    static let seven: KeyCode = 0x1A, minus: KeyCode = 0x1B, eight: KeyCode = 0x1C, zero: KeyCode = 0x1D
    static let rightBracket: KeyCode = 0x1E, o: KeyCode = 0x1F, u: KeyCode = 0x20, leftBracket: KeyCode = 0x21
    static let i: KeyCode = 0x22, p: KeyCode = 0x23, `return`: KeyCode = 0x24, l: KeyCode = 0x25
    static let j: KeyCode = 0x26, quote: KeyCode = 0x27, k: KeyCode = 0x28, semicolon: KeyCode = 0x29
    static let backslash: KeyCode = 0x2A, comma: KeyCode = 0x2B, slash: KeyCode = 0x2C, n: KeyCode = 0x2D
    static let m: KeyCode = 0x2E, period: KeyCode = 0x2F, tab: KeyCode = 0x30, space: KeyCode = 0x31
    static let grave: KeyCode = 0x32, delete: KeyCode = 0x33, escape: KeyCode = 0x35
    static let rightCommand: KeyCode = 0x36, command: KeyCode = 0x37, leftShift: KeyCode = 0x38
    static let capsLock: KeyCode = 0x39, option: KeyCode = 0x3A, control: KeyCode = 0x3B
    static let rightShift: KeyCode = 0x3C, rightOption: KeyCode = 0x3D, rightControl: KeyCode = 0x3E
    static let function: KeyCode = 0x3F
    static let f1: KeyCode = 0x7A, f2: KeyCode = 0x78, f3: KeyCode = 0x63, f4: KeyCode = 0x76
    static let f5: KeyCode = 0x60, f6: KeyCode = 0x61, f7: KeyCode = 0x62, f8: KeyCode = 0x64
    static let f9: KeyCode = 0x65, f10: KeyCode = 0x6D, f11: KeyCode = 0x67, f12: KeyCode = 0x6F
    static let f13: KeyCode = 0x69, f14: KeyCode = 0x6B, f15: KeyCode = 0x71, f16: KeyCode = 0x6A
    static let f17: KeyCode = 0x40, f18: KeyCode = 0x4F, f19: KeyCode = 0x50
    static let help: KeyCode = 0x72, home: KeyCode = 0x73, pageUp: KeyCode = 0x74, forwardDelete: KeyCode = 0x75
    static let end: KeyCode = 0x77, pageDown: KeyCode = 0x79
    static let leftArrow: KeyCode = 0x7B, rightArrow: KeyCode = 0x7C, downArrow: KeyCode = 0x7D, upArrow: KeyCode = 0x7E
    static let jisYen: KeyCode = 0x5D, jisUnderscore: KeyCode = 0x5E, jisKeypadComma: KeyCode = 0x5F
    static let jisEisu: KeyCode = 0x66, jisKana: KeyCode = 0x68
    static let keypad0: KeyCode = 0x52, keypad1: KeyCode = 0x53, keypad2: KeyCode = 0x54, keypad3: KeyCode = 0x55
    static let keypad4: KeyCode = 0x56, keypad5: KeyCode = 0x57, keypad6: KeyCode = 0x58, keypad7: KeyCode = 0x59
    static let keypad8: KeyCode = 0x5B, keypad9: KeyCode = 0x5C, keypadEnter: KeyCode = 0x4C
    static let keypadDecimal: KeyCode = 0x41, keypadMinus: KeyCode = 0x4E, keypadEquals: KeyCode = 0x51
}

public enum PhysicalLayout: Sendable, Hashable {
    case ansi, iso, jis
}

/// The cat's keyboard, by its physical layout. The keys themselves live in the core
/// (`KeyboardGeometry::make`); the view sends the layout (`catav_set_physical_layout`).
public struct KeyboardGeometry: Sendable, Equatable {
    public let layout: PhysicalLayout

    public static func make(_ layout: PhysicalLayout) -> KeyboardGeometry {
        KeyboardGeometry(layout: layout)
    }
}
