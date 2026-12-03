import Foundation

// Mirrors of CatKit's settings values (CatKit/Behavior/ModuleSettings.swift) under its names: the
// options a module declares come from the core's catalog (`BehaviorCatalog.standard`); a value is
// read and changed here, in Swift, so SwiftUI's bindings don't cross the bridge per render. The
// core takes a value as the contract's `Settings` JSON and checks every key against its catalog.

/// A stored option value.
public enum SettingValue: Sendable, Equatable {
    case bool(Bool)
    case number(Double)
}

/// A typed option of a module, with its default. Read and written through `ModuleSettings`.
public struct SettingKey<Value: Sendable>: Sendable {
    public let module: ModuleID
    public let name: String
    public let defaultValue: Value
    /// Where its value is stored: "module.name".
    public let storageKey: String

    public init(_ module: ModuleID, _ name: String, default defaultValue: Value) {
        self.module = module
        self.name = name
        self.defaultValue = defaultValue
        storageKey = "\(module).\(name)"
    }

    /// The key stored under `storageKey` ("module.name"); nil without a module.
    init?(storageKey: String, default defaultValue: Value) {
        let parts = storageKey.split(separator: ".", maxSplits: 1)
        guard parts.count == 2 else { return nil }
        self.init(ModuleID(String(parts[0])), String(parts[1]), default: defaultValue)
    }
}

/// How Settings shows an option.
public enum SettingKind: Sendable {
    case toggle
    /// Labelled values; any other value is still accepted (and kept).
    case choice([(label: String, value: Double)])
    case slider(ClosedRange<Double>)
    /// Minutes from midnight.
    case timeOfDay
    /// A place the person may set (the spec's own key is whether one is set): latitude and longitude
    /// in degrees, rounded to 0.1°. Settings shows it with "Use My Location" and "Clear".
    case location(latitude: SettingKey<Double>, longitude: SettingKey<Double>)
}

/// An option a module declares, for Settings to show (from the core's catalog).
public struct SettingSpec: Sendable {
    /// The module the option belongs to.
    public let module: ModuleID
    /// The key's name, unique within its module.
    public let name: String
    /// Where its value is stored: "module.name" (see `SettingKey.storageKey`).
    public let storageKey: String
    public let title: String
    public let footnote: String?
    public let kind: SettingKind
    public let defaultValue: SettingValue
    /// Shown only while this other option (a toggle of the same module) is on.
    public let shownWhen: String?
    /// Shown only while this other option (a choice of the same module) has this value.
    public let shownWhenEquals: (name: String, value: Double)?
}

/// The module switches and option values the person chose (a mirror of CatKit's
/// `ModuleSettings`). Anything not set is at its default, so an empty one is the cat as it ships.
/// Any value is kept, not just a declared choice.
///
/// It encodes as the contract's `Settings` JSON: `{"<module id>":bool, "<module>.<name>":bool|
/// number, …}`, the explicitly set values. The core refuses the whole value for a key its catalog
/// doesn't have (`catav_set_config`).
public struct ModuleSettings: Sendable, Equatable {
    /// Switches by module name, options by `SettingKey.storageKey` ("module.name"). Public only
    /// for Task 4's `Catav/Debug/RustEnergyProbe.swift`, which sets its presets by key and can't
    /// change before the app's switch (Task 11); everything else uses the API below. Private
    /// once the probe uses the typed keys.
    public var values: [String: SettingValue] = [:]

    public init() {}

    public func isOn(_ id: ModuleID, default on: Bool) -> Bool {
        if case .bool(let v)? = values[id.name] { v } else { on }
    }

    /// Whether `module` is on: its switch, else its default.
    public func isOn(_ module: some BehaviorModule) -> Bool { isOn(module.id, default: module.enabledByDefault) }

    public mutating func set(_ id: ModuleID, on: Bool) { values[id.name] = .bool(on) }

    public subscript(_ key: SettingKey<Double>) -> Double {
        get { if case .number(let v)? = values[key.storageKey] { v } else { key.defaultValue } }
        set { values[key.storageKey] = .number(newValue) }
    }

    public subscript(_ key: SettingKey<Bool>) -> Bool {
        get { if case .bool(let v)? = values[key.storageKey] { v } else { key.defaultValue } }
        set { values[key.storageKey] = .bool(newValue) }
    }

    /// A declared option's value, untyped (for Settings, which shows options it doesn't know).
    public subscript(spec spec: SettingSpec) -> SettingValue {
        get { values[spec.storageKey] ?? spec.defaultValue }
        set { values[spec.storageKey] = newValue }
    }

    /// Whether Settings shows `spec`, one of `specs` (its module's options): its toggle is on and its
    /// choice has the value it waits for, if it depends on them. The core's
    /// `ModuleSettings::shows`, here so SwiftUI can ask on every render.
    public func shows(_ spec: SettingSpec, in specs: [SettingSpec]) -> Bool {
        if let name = spec.shownWhen, let toggle = specs.first(where: { $0.name == name }) {
            guard case .bool(true) = self[spec: toggle] else { return false }
        }
        if let w = spec.shownWhenEquals, let choice = specs.first(where: { $0.name == w.name }) {
            guard case .number(let v) = self[spec: choice], v == w.value else { return false }
        }
        return true
    }

    /// Forgets a place (a `.location` spec): no longer set, and its coordinates zeroed (they're stored).
    public mutating func clearLocation(_ spec: SettingSpec) {
        guard case let .location(latitude, longitude) = spec.kind else { return }
        self[spec: spec] = .bool(false)
        self[latitude] = 0
        self[longitude] = 0
    }

    /// The explicitly set values: switches keyed by module name, options by `storageKey`.
    public var entries: [(key: String, value: SettingValue)] {
        values.map { ($0.key, $0.value) }
    }
}

extension SettingValue: Codable {
    /// A JSON `true`/`false` or number.
    public init(from decoder: any Decoder) throws {
        let c = try decoder.singleValueContainer()
        if let b = try? c.decode(Bool.self) { self = .bool(b) } else { self = .number(try c.decode(Double.self)) }
    }

    public func encode(to encoder: any Encoder) throws {
        var c = encoder.singleValueContainer()
        switch self {
        case .bool(let b): try c.encode(b)
        case .number(let n): try c.encode(n)
        }
    }
}

extension ModuleSettings: Codable {
    /// The contract's `Settings`: the values as one JSON object.
    public init(from decoder: any Decoder) throws {
        values = try decoder.singleValueContainer().decode([String: SettingValue].self)
    }

    public func encode(to encoder: any Encoder) throws {
        var c = encoder.singleValueContainer()
        try c.encode(values)
    }
}
