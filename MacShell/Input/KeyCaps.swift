import Foundation

// What `LayoutLabels` needs of the cat's keyboard: its keys, with their role and fixed symbol,
// and the US fallback labels. The tables are the core's (`catav_keyboard_json`); the types
// (`KeyCap`, `KeyRole`, `ModifierKind`, `Side`, `USKeyLabels`, under the names 1.0.0 used) are decoded from its
// JSON once per layout for the life of the process.

/// One key on the cat's keyboard (its code, role and fixed symbol; the core keeps its position).
public struct KeyCap: Sendable, Equatable {
    public let code: KeyCode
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

    /// From the core's name: `character`, `space`, `special` or `modifier:<kind>:<side>`.
    init?(name: String) {
        switch name {
        case "character": self = .character
        case "space": self = .space
        case "special": self = .special
        default:
            let parts = name.split(separator: ":").map(String.init)
            guard parts.count == 3, parts[0] == "modifier",
                  let kind = ["shift": ModifierKind.shift, "control": .control, "option": .option, "command": .command,
                              "function": .function, "capsLock": .capsLock][parts[1]],
                  let side = ["left": Side.left, "right": .right][parts[2]] else { return nil }
            self = .modifier(kind, side)
        }
    }
}

extension KeyboardGeometry {
    /// Every key of the layout, in the core's order. Empty if the core can't be asked.
    public var keys: [KeyCap] { CoreQuery.keyboard(layout)?.keys ?? [] }
}

/// Fallback keycap labels (US layout), used until the app supplies labels from the active input source.
public enum USKeyLabels {
    public static let labels: [KeyCode: String] = CoreQuery.keyboard(.ansi)?.usLabels ?? [:]
}
