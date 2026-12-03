import Carbon
import Foundation

/// Keycap labels for the active input source, so a Ukrainian layout shows "Ф" on the A key.
public enum LayoutLabels {
    public static func current() -> TISInputSource? {
        TISCopyCurrentKeyboardLayoutInputSource()?.takeRetainedValue()
    }

    public static func inputSource(id: String) -> TISInputSource? {
        let filter = [kTISPropertyInputSourceID as String: id] as CFDictionary
        guard let list = TISCreateInputSourceList(filter, true)?.takeRetainedValue() as? [TISInputSource] else { return nil }
        return list.first
    }

    /// The physical keyboard type of the built-in/primary keyboard.
    public static func physicalLayout() -> PhysicalLayout {
        switch Int(KBGetLayoutType(Int16(LMGetKbdType()))) {
        case kKeyboardISO: .iso
        case kKeyboardJIS: .jis
        default: .ansi
        }
    }

    /// Labels for every key in `geometry`: translated characters for character keys,
    /// fixed symbols for the rest. Single letters are uppercased like real keycaps.
    public static func labels(for source: TISInputSource, geometry: KeyboardGeometry) -> [KeyCode: String] {
        var out: [KeyCode: String] = [:]
        let layoutData = TISGetInputSourceProperty(source, kTISPropertyUnicodeKeyLayoutData)
        for cap in geometry.keys {
            switch cap.role {
            case .character:
                if let ptr = layoutData, let s = translate(cap.code, layoutData: ptr) {
                    out[cap.code] = s
                } else if let fallback = USKeyLabels.labels[cap.code] {
                    out[cap.code] = fallback
                }
            case .space:
                out[cap.code] = ""
            default:
                if let symbol = cap.symbol { out[cap.code] = symbol }
            }
        }
        return out
    }

    private static func translate(_ code: KeyCode, layoutData: UnsafeMutableRawPointer) -> String? {
        let data = Unmanaged<CFData>.fromOpaque(layoutData).takeUnretainedValue()
        guard let bytes = CFDataGetBytePtr(data) else { return nil }
        return bytes.withMemoryRebound(to: UCKeyboardLayout.self, capacity: 1) { layout -> String? in
            var deadKeyState: UInt32 = 0
            var length = 0
            var chars = [UniChar](repeating: 0, count: 4)
            let status = UCKeyTranslate(layout, code, UInt16(kUCKeyActionDisplay), 0, UInt32(LMGetKbdType()),
                                        OptionBits(kUCKeyTranslateNoDeadKeysMask), &deadKeyState, chars.count, &length, &chars)
            guard status == noErr, length > 0 else { return nil }
            let s = String(utf16CodeUnits: chars, count: length)
            guard let scalar = s.unicodeScalars.first, scalar.value >= 0x20, scalar.value != 0x7F else { return nil }
            return s.count == 1 ? s.uppercased() : s
        }
    }
}
