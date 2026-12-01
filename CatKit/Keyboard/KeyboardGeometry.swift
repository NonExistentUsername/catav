import CoreGraphics

/// One key on the cat's keyboard. `rect` is in key units (u), origin top-left, y down,
/// covering the key's full pitch (renderers inset it for gaps).
public struct KeyCap: Sendable, Equatable {
    public let code: KeyCode
    public let rect: CGRect
    public let role: KeyRole
    /// Fixed glyph for non-character keys ("⇧", "⏎", …). `nil` for character keys and space.
    public let symbol: String?
}

public enum PhysicalLayout: Sendable, Hashable {
    case ansi, iso, jis
}

/// A MacBook-style keyboard without the function row, plus a thin strip on top that
/// stands in for Escape and the F-keys.
public struct KeyboardGeometry: Sendable {
    public static let rowOrigin: CGFloat = 0.45
    public static let rowPitch: CGFloat = 1.0
    public static let width: CGFloat = 14.5

    public let layout: PhysicalLayout
    public let keys: [KeyCap]
    public let size: CGSize
    public let stripRect: CGRect

    private let index: [KeyCode: Int]

    init(layout: PhysicalLayout, keys: [KeyCap]) {
        self.layout = layout
        self.keys = keys
        self.size = CGSize(width: Self.width, height: Self.rowOrigin + 5 * Self.rowPitch)
        self.stripRect = CGRect(x: 0, y: 0, width: Self.width, height: 0.35)
        var index: [KeyCode: Int] = [:]
        for (i, key) in keys.enumerated() { index[key.code] = i }
        self.index = index
    }

    /// The cap for a key code, resolving keys this layout lacks to their nearest MacBook
    /// equivalent (forward delete → delete, keypad digits → number row, …). `nil` if unmapped.
    public func cap(for code: KeyCode) -> KeyCap? {
        if let i = index[code] { return keys[i] }
        if let alias = Self.aliases[code], let i = index[alias] { return keys[i] }
        return nil
    }

    /// The slot in the top strip for Escape and F1–F19 (F13+ share the last slot).
    public func stripTarget(for code: KeyCode) -> CGRect? {
        guard let slot = Self.stripSlots[code] else { return nil }
        let w = stripRect.width / 13
        return CGRect(x: CGFloat(slot) * w, y: stripRect.minY, width: w, height: stripRect.height)
    }

    public static func make(_ layout: PhysicalLayout) -> KeyboardGeometry {
        switch layout {
        case .ansi: return KeyboardGeometry(layout: .ansi, keys: ansiKeys())
        case .iso: return KeyboardGeometry(layout: .iso, keys: isoKeys())
        case .jis: return KeyboardGeometry(layout: .jis, keys: jisKeys())
        }
    }

    // MARK: - Layout tables

    private typealias Spec = (code: KeyCode, width: CGFloat, role: KeyRole, symbol: String?)

    private static func ch(_ code: KeyCode) -> Spec { (code, 1, .character, nil) }
    private static func sp(_ code: KeyCode, _ w: CGFloat, _ s: String) -> Spec { (code, w, .special, s) }
    private static func mod(_ code: KeyCode, _ w: CGFloat, _ k: ModifierKind, _ side: Side, _ s: String) -> Spec {
        (code, w, .modifier(k, side), s)
    }

    private static func row(_ r: Int, _ specs: [Spec], startX: CGFloat = 0) -> [KeyCap] {
        var x = startX
        let y = rowOrigin + CGFloat(r) * rowPitch
        return specs.map { spec in
            defer { x += spec.width }
            return KeyCap(code: spec.code, rect: CGRect(x: x, y: y, width: spec.width, height: rowPitch),
                          role: spec.role, symbol: spec.symbol)
        }
    }

    private static let digits: [KeyCode] = [.one, .two, .three, .four, .five, .six, .seven, .eight, .nine, .zero]
    private static let qRow: [KeyCode] = [.q, .w, .e, .r, .t, .y, .u, .i, .o, .p]
    private static let aRow: [KeyCode] = [.a, .s, .d, .f, .g, .h, .j, .k, .l]
    private static let zRow: [KeyCode] = [.z, .x, .c, .v, .b, .n, .m, .comma, .period, .slash]

    /// Bottom row arrows: ← and → full height, ↑ and ↓ stacked half-height in the middle column.
    private static func arrows(startX: CGFloat) -> [KeyCap] {
        let y = rowOrigin + 4 * rowPitch
        return [
            KeyCap(code: .leftArrow, rect: CGRect(x: startX, y: y, width: 1, height: 1), role: .special, symbol: "←"),
            KeyCap(code: .upArrow, rect: CGRect(x: startX + 1, y: y, width: 1, height: 0.5), role: .special, symbol: "↑"),
            KeyCap(code: .downArrow, rect: CGRect(x: startX + 1, y: y + 0.5, width: 1, height: 0.5), role: .special, symbol: "↓"),
            KeyCap(code: .rightArrow, rect: CGRect(x: startX + 2, y: y, width: 1, height: 1), role: .special, symbol: "→"),
        ]
    }

    private static func macBottomRow() -> [KeyCap] {
        row(4, [
            mod(.function, 1, .function, .left, "fn"),
            mod(.control, 1, .control, .left, "⌃"),
            mod(.option, 1, .option, .left, "⌥"),
            mod(.command, 1.25, .command, .left, "⌘"),
            (.space, 5, .space, nil),
            mod(.rightCommand, 1.25, .command, .right, "⌘"),
            mod(.rightOption, 1, .option, .right, "⌥"),
        ]) + arrows(startX: 11.5)
    }

    private static func ansiKeys() -> [KeyCap] {
        row(0, [ch(.grave)] + digits.map(ch) + [ch(.minus), ch(.equal), sp(.delete, 1.5, "⌫")])
        + row(1, [sp(.tab, 1.5, "⇥")] + qRow.map(ch) + [ch(.leftBracket), ch(.rightBracket), ch(.backslash)])
        + row(2, [mod(.capsLock, 1.75, .capsLock, .left, "⇪")] + aRow.map(ch) + [ch(.semicolon), ch(.quote), sp(.return, 1.75, "⏎")])
        + row(3, [mod(.leftShift, 2.25, .shift, .left, "⇧")] + zRow.map(ch) + [mod(.rightShift, 2.25, .shift, .right, "⇧")])
        + macBottomRow()
    }

    /// Tall Return occupying the right column of rows 1–2 (the ISO/JIS "L" simplified to a rectangle).
    private static func tallReturn() -> KeyCap {
        KeyCap(code: .return, rect: CGRect(x: 13.5, y: rowOrigin + rowPitch, width: 1, height: 2 * rowPitch),
               role: .special, symbol: "⏎")
    }

    private static func isoKeys() -> [KeyCap] {
        row(0, [ch(.isoSection)] + digits.map(ch) + [ch(.minus), ch(.equal), sp(.delete, 1.5, "⌫")])
        + row(1, [sp(.tab, 1.5, "⇥")] + qRow.map(ch) + [ch(.leftBracket), ch(.rightBracket)])
        + row(2, [mod(.capsLock, 1.5, .capsLock, .left, "⇪")] + aRow.map(ch) + [ch(.semicolon), ch(.quote), ch(.backslash)])
        + [tallReturn()]
        + row(3, [mod(.leftShift, 1.25, .shift, .left, "⇧"), ch(.grave)] + zRow.map(ch) + [mod(.rightShift, 2.25, .shift, .right, "⇧")])
        + macBottomRow()
    }

    private static func jisKeys() -> [KeyCap] {
        row(0, digits.map(ch) + [ch(.minus), ch(.equal), ch(.jisYen), sp(.delete, 1.5, "⌫")])
        + row(1, [sp(.tab, 1.5, "⇥")] + qRow.map(ch) + [ch(.leftBracket), ch(.rightBracket)])
        + row(2, [mod(.control, 1.5, .control, .left, "⌃")] + aRow.map(ch) + [ch(.semicolon), ch(.quote), ch(.backslash)])
        + [tallReturn()]
        + row(3, [mod(.leftShift, 2.25, .shift, .left, "⇧")] + zRow.map(ch) + [ch(.jisUnderscore), mod(.rightShift, 1.25, .shift, .right, "⇧")])
        + row(4, [
            mod(.function, 1, .function, .left, "fn"),
            mod(.capsLock, 1, .capsLock, .left, "⇪"),
            mod(.option, 1, .option, .left, "⌥"),
            mod(.command, 1.25, .command, .left, "⌘"),
            sp(.jisEisu, 1.25, "英数"),
            (.space, 3.5, .space, nil),
            sp(.jisKana, 1.25, "かな"),
            mod(.rightCommand, 1.25, .command, .right, "⌘"),
        ]) + arrows(startX: 11.5)
    }

    /// Keys a MacBook lacks, mapped to the key a MacBook user would press instead.
    private static let aliases: [KeyCode: KeyCode] = [
        .forwardDelete: .delete, .rightControl: .control, .rightOption: .option,
        .home: .leftArrow, .end: .rightArrow, .pageUp: .upArrow, .pageDown: .downArrow,
        .keypad0: .zero, .keypad1: .one, .keypad2: .two, .keypad3: .three, .keypad4: .four,
        .keypad5: .five, .keypad6: .six, .keypad7: .seven, .keypad8: .eight, .keypad9: .nine,
        .keypadEnter: .return, .keypadDecimal: .period, .keypadMinus: .minus, .keypadEquals: .equal,
        0x43: .eight, 0x45: .equal, 0x4B: .slash, // keypad * + /
        .jisKeypadComma: .comma, .isoSection: .grave, .grave: .isoSection,
        .jisYen: .backslash, .jisUnderscore: .slash, .jisEisu: .command, .jisKana: .rightCommand,
        .function: .control,
    ]

    private static let stripSlots: [KeyCode: Int] = [
        .escape: 0, .f1: 1, .f2: 2, .f3: 3, .f4: 4, .f5: 5, .f6: 6, .f7: 7, .f8: 8, .f9: 9,
        .f10: 10, .f11: 11, .f12: 12, .f13: 12, .f14: 12, .f15: 12, .f16: 12, .f17: 12, .f18: 12, .f19: 12,
    ]
}
