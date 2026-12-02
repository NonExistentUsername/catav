import Foundation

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

/// An option a module declares, for Settings to show.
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

    /// A toggle.
    public init(_ key: SettingKey<Bool>, title: String, footnote: String? = nil, shownWhen: SettingKey<Bool>? = nil) {
        self.init(module: key.module, name: key.name, storageKey: key.storageKey, title: title, footnote: footnote,
                  kind: .toggle, defaultValue: .bool(key.defaultValue), shownWhen: shownWhen)
    }

    /// A choice, slider or time of day.
    public init(_ key: SettingKey<Double>, title: String, footnote: String? = nil, kind: SettingKind,
                shownWhen: SettingKey<Bool>? = nil) {
        self.init(module: key.module, name: key.name, storageKey: key.storageKey, title: title, footnote: footnote,
                  kind: kind, defaultValue: .number(key.defaultValue), shownWhen: shownWhen, equals: nil)
    }

    /// A place the person may set: `located` says whether one is, `latitude` and `longitude` hold it.
    public init(location located: SettingKey<Bool>, latitude: SettingKey<Double>, longitude: SettingKey<Double>,
                title: String, footnote: String? = nil) {
        self.init(module: located.module, name: located.name, storageKey: located.storageKey, title: title,
                  footnote: footnote, kind: .location(latitude: latitude, longitude: longitude),
                  defaultValue: .bool(located.defaultValue), shownWhen: nil)
    }

    /// A choice, slider or time of day shown only while `choice` has `value` (a Custom level, say).
    public init(_ key: SettingKey<Double>, title: String, footnote: String? = nil, kind: SettingKind,
                shownWhen choice: SettingKey<Double>, equals value: Double) {
        self.init(module: key.module, name: key.name, storageKey: key.storageKey, title: title, footnote: footnote,
                  kind: kind, defaultValue: .number(key.defaultValue), shownWhen: nil, equals: (choice.name, value))
    }

    private init(module: ModuleID, name: String, storageKey: String, title: String, footnote: String?,
                 kind: SettingKind, defaultValue: SettingValue, shownWhen: SettingKey<Bool>?,
                 equals: (name: String, value: Double)? = nil) {
        self.module = module
        self.name = name
        self.storageKey = storageKey
        self.title = title
        self.footnote = footnote
        self.kind = kind
        self.defaultValue = defaultValue
        self.shownWhen = shownWhen?.name
        self.shownWhenEquals = equals
    }
}

/// The module switches and option values the person chose. Anything not set is at its default, so
/// an empty one is the cat as it ships. Any value is kept, not just a declared choice.
public struct ModuleSettings: Sendable, Equatable {
    /// Switches by module name, options by `SettingKey.storageKey` ("module.name"). One dictionary
    /// keeps the brain's facts (which carry the config) cheap to hand to every condition and rule.
    private var values: [String: SettingValue] = [:]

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
    /// choice has the value it waits for, if it depends on them.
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
