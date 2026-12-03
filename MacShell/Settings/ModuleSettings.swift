import Foundation

/// A stored option value.
public enum SettingValue: Sendable, Equatable {
    case bool(Bool)
    case number(Double)
}

/// The module switches and option values the person chose (a mirror of CatKit's
/// `ModuleSettings`). Anything not set is at its default, so an empty one is the cat as it ships.
///
/// It encodes as the contract's `Settings` JSON: `{"<module id>":bool, "<module>.<name>":bool|
/// number, …}`, the explicitly set values. The core checks every key against its catalog and
/// refuses the whole value for one it doesn't know (`catav_set_config`). Task 7 adds the typed
/// API (`isOn`, `set(_:on:)`, the subscripts) and the store.
public struct ModuleSettings: Sendable, Equatable {
    /// Switches by module id, options by storage key ("module.name").
    public var values: [String: SettingValue] = [:]

    public init() {}
}

extension SettingValue: Encodable {
    /// A JSON `true`/`false` or number.
    public func encode(to encoder: any Encoder) throws {
        var c = encoder.singleValueContainer()
        switch self {
        case .bool(let b): try c.encode(b)
        case .number(let n): try c.encode(n)
        }
    }
}

extension ModuleSettings: Encodable {
    /// `values` as one JSON object.
    public func encode(to encoder: any Encoder) throws {
        var c = encoder.singleValueContainer()
        try c.encode(values)
    }
}
