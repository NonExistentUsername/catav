import CoreGraphics
import Foundation

/// The pure part of the keyboard event tap: what to do with each Quartz event.
public enum EventTapLogic {
    public enum Decision: Equatable, Sendable {
        /// macOS disabled the tap (timeout or user input); turn it back on.
        case reenable
        case event(KeyEvent)
        case ignore
    }

    public static func decide(type: CGEventType, event: CGEvent?) -> Decision {
        switch type {
        case .tapDisabledByTimeout, .tapDisabledByUserInput:
            return .reenable
        case .keyDown, .keyUp, .flagsChanged:
            guard let event, let k = keyEvent(type: type, event: event) else { return .ignore }
            return .event(k)
        default:
            return .ignore
        }
    }

    public static func keyEvent(type: CGEventType, event: CGEvent) -> KeyEvent? {
        let code = KeyCode(truncatingIfNeeded: event.getIntegerValueField(.keyboardEventKeycode))
        let flags = event.flags
        let mods = modifiers(flags)
        switch type {
        case .keyDown, .keyUp:
            var length = 0
            var chars = [UniChar](repeating: 0, count: 8)
            event.keyboardGetUnicodeString(maxStringLength: chars.count, actualStringLength: &length, unicodeString: &chars)
            let text = length > 0 ? String(utf16CodeUnits: chars, count: length) : ""
            return KeyEvent(kind: type == .keyDown ? .down : .up, code: code,
                            isRepeat: event.getIntegerValueField(.keyboardEventAutorepeat) != 0,
                            characters: text, modifiers: mods, time: 0)
        case .flagsChanged:
            guard let mask = deviceMask[code] else { return nil }
            let isDown = flags.rawValue & mask != 0
            return KeyEvent(kind: .flagsChanged(isDown: isDown), code: code, modifiers: mods, time: 0)
        default:
            return nil
        }
    }

    static func modifiers(_ f: CGEventFlags) -> ModifierSet {
        var m: ModifierSet = []
        if f.contains(.maskShift) { m.insert(.shift) }
        if f.contains(.maskControl) { m.insert(.control) }
        if f.contains(.maskAlternate) { m.insert(.option) }
        if f.contains(.maskCommand) { m.insert(.command) }
        if f.contains(.maskSecondaryFn) { m.insert(.function) }
        if f.contains(.maskAlphaShift) { m.insert(.capsLock) }
        return m
    }

    /// Per-key "is this exact modifier down" bits (device-dependent flags, plus caps/fn).
    private static let deviceMask: [KeyCode: UInt64] = [
        .control: 0x0000_0001, .rightControl: 0x0000_2000,
        .leftShift: 0x0000_0002, .rightShift: 0x0000_0004,
        .command: 0x0000_0008, .rightCommand: 0x0000_0010,
        .option: 0x0000_0020, .rightOption: 0x0000_0040,
        .capsLock: CGEventFlags.maskAlphaShift.rawValue,
        .function: CGEventFlags.maskSecondaryFn.rawValue,
    ]
}
