import CoreGraphics

// What `LayoutLabels` needs of the cat's keyboard: its keys, with their role and fixed symbol.
// Copied from CatKit/Keyboard/{KeyboardGeometry,KeyCode,USKeyLabels}.swift (the layout tables,
// without the lookup aliases and the top strip, which the core draws with); the core owns the
// geometry the cat uses, so this is only the keycap labelling's view of it.

/// One key on the cat's keyboard. `rect` is in key units (u), origin top-left, y down,
/// covering the key's full pitch (renderers inset it for gaps).
public struct KeyCap: Sendable, Equatable {
    public let code: KeyCode
    public let rect: CGRect
    public let role: KeyRole
    /// Fixed glyph for non-character keys ("⇧", "⏎", …). `nil` for character keys and space.
    public let symbol: String?
}

public enum Side: Sendable, Hashable {
    case left, right
}

public enum ModifierKind: Sendable, Hashable {
    case shift, control, option, command, function, capsLock
}

public enum KeyRole: Sendable, Equatable {
    /// Produces text (letters, digits, punctuation) — labelled from the active input source.
    case character
    case space
    case modifier(ModifierKind, Side)
    /// Tab, Return, Delete, arrows, JIS mode keys — labelled with a fixed symbol.
    case special
}

extension KeyboardGeometry {
    public static let rowOrigin: CGFloat = 0.45
    public static let rowPitch: CGFloat = 1.0
    public static let width: CGFloat = 14.5

    /// Every key of the layout, in key units.
    public var keys: [KeyCap] {
        switch layout {
        case .ansi: Self.ansiKeys()
        case .iso: Self.isoKeys()
        case .jis: Self.jisKeys()
        }
    }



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
}

/// Fallback keycap labels (US layout), used until the app supplies labels from the active input source.
public enum USKeyLabels {
    public static let labels: [KeyCode: String] = {
        let pairs: [(KeyCode, String)] = [
            (.a, "A"), (.s, "S"), (.d, "D"), (.f, "F"), (.h, "H"), (.g, "G"), (.z, "Z"), (.x, "X"), (.c, "C"),
            (.v, "V"), (.b, "B"), (.q, "Q"), (.w, "W"), (.e, "E"), (.r, "R"), (.y, "Y"), (.t, "T"), (.one, "1"),
            (.two, "2"), (.three, "3"), (.four, "4"), (.six, "6"), (.five, "5"), (.equal, "="), (.nine, "9"),
            (.seven, "7"), (.minus, "-"), (.eight, "8"), (.zero, "0"), (.rightBracket, "]"), (.o, "O"), (.u, "U"),
            (.leftBracket, "["), (.i, "I"), (.p, "P"), (.l, "L"), (.j, "J"), (.quote, "'"), (.k, "K"),
            (.semicolon, ";"), (.backslash, "\\"), (.comma, ","), (.slash, "/"), (.n, "N"), (.m, "M"),
            (.period, "."), (.grave, "`"), (.isoSection, "§"), (.jisYen, "¥"), (.jisUnderscore, "_"),
        ]
        return Dictionary(uniqueKeysWithValues: pairs)
    }()
}
