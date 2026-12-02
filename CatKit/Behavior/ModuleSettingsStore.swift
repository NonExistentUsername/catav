import Foundation

/// Keeps the person's module switches and options in their preferences: a switch under
/// `catav.<module>.on`, an option under `catav.<module>.<key>`. Only values the person set are
/// stored, so anything untouched follows the module's (possibly newer) default.
public enum ModuleSettingsStore {
    /// Pre-phase-8 keys and where they live now.
    static let legacyKeys: [(old: String, new: String, isBool: Bool)] = [
        ("catav.sleepDelay", "catav.sleep.fallAsleepAfter", false),
        ("catav.bedtimeEnabled", "catav.sleep.bedtime", true),
        ("catav.bedtimeStart", "catav.sleep.bedtimeStart", false),
        ("catav.bedtimeEnd", "catav.sleep.bedtimeEnd", false),
        ("catav.reactionsEnabled", "catav.reactions.on", true),
        ("catav.breakRemindersEnabled", "catav.breakReminders.on", true),
        ("catav.breakInterval", "catav.breakReminders.every", false),
        ("catav.purrEnabled", "catav.petting.purr", true),
        ("catav.purrVolume", "catav.petting.purrVolume", false),
        ("catav.popcornWhileWatching", "catav.popcorn.on", true),
    ]

    static func switchKey(_ id: ModuleID) -> String { "catav.\(id).on" }
    static func optionKey(_ storageKey: String) -> String { "catav.\(storageKey)" }

    public static func load(from defaults: UserDefaults, modules: [any BehaviorModule]) -> ModuleSettings {
        var s = ModuleSettings()
        for m in modules {
            if m.switchable, defaults.object(forKey: switchKey(m.id)) != nil {
                s.set(m.id, on: defaults.bool(forKey: switchKey(m.id)))
            }
            for spec in m.settings where defaults.object(forKey: optionKey(spec.storageKey)) != nil {
                let key = optionKey(spec.storageKey)
                switch spec.defaultValue {
                case .bool: s[spec: spec] = .bool(defaults.bool(forKey: key))
                case .number: s[spec: spec] = .number(defaults.double(forKey: key))
                }
            }
            // A place's coordinates are stored beside its spec.
            for spec in m.settings {
                guard case let .location(latitude, longitude) = spec.kind else { continue }
                for k in [latitude, longitude] where defaults.object(forKey: optionKey(k.storageKey)) != nil {
                    s[k] = defaults.double(forKey: optionKey(k.storageKey))
                }
            }
        }
        return s
    }

    public static func save(_ settings: ModuleSettings, to defaults: UserDefaults, modules: [any BehaviorModule]) {
        let switchable = Set(modules.filter(\.switchable).map(\.id.name))
        for (key, value) in settings.entries {
            let name: String
            if switchable.contains(key) { name = switchKey(ModuleID(key)) } else if key.contains(".") { name = optionKey(key) } else { continue }
            switch value {
            case .bool(let b): defaults.set(b, forKey: name)
            case .number(let n): defaults.set(n, forKey: name)
            }
        }
    }

    /// Copies pre-phase-8 values to their module keys, once: only where the module key is absent.
    /// The old keys stay, so an older build sharing these preferences keeps working.
    public static func migrateLegacyKeys(in defaults: UserDefaults) {
        for k in legacyKeys where defaults.object(forKey: k.new) == nil && defaults.object(forKey: k.old) != nil {
            if k.isBool { defaults.set(defaults.bool(forKey: k.old), forKey: k.new) } else { defaults.set(defaults.double(forKey: k.old), forKey: k.new) }
        }
    }
}
