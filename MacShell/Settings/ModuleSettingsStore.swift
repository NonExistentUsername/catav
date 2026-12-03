import CoreFoundation
import Foundation

/// Keeps the person's module switches and options in their preferences (a mirror of CatKit's
/// `ModuleSettingsStore`): a switch under `catav.<module>.on`, an option under
/// `catav.<module>.<key>`. Only values the person set are stored, so anything untouched follows
/// the module's (possibly newer) default. Which keys are read and written, and the migration of
/// the pre-phase-8 keys, are the core's (`catav_settings_load`, `catav_settings_save`); this side
/// reads and writes UserDefaults.
public enum ModuleSettingsStore {
    /// The person's settings. Pre-phase-8 values are first copied to their module keys, once (only
    /// where the module key is absent); the old keys stay, so an older build sharing these
    /// preferences keeps working. Everything at its default if the core can't read them.
    public static func load(from defaults: UserDefaults) -> ModuleSettings {
        guard let reply = CoreQuery.loadSettings(snapshot(defaults)) else { return ModuleSettings() }
        write(reply.writes, to: defaults)
        for key in reply.removes { defaults.removeObject(forKey: key) }
        return reply.settings
    }

    /// Stores the values set (nothing if the core refuses the settings: a key its catalog doesn't
    /// have).
    public static func save(_ settings: ModuleSettings, to defaults: UserDefaults) {
        guard let writes = CoreQuery.saveSettings(settings) else { return }
        write(writes, to: defaults)
    }

    /// Every `catav.*` value that is a Bool or a finite number: all the store can read. A Bool is
    /// told from a number by its type (UserDefaults keeps them apart; both are `NSNumber`s).
    static func snapshot(_ defaults: UserDefaults) -> [String: SettingValue] {
        var out: [String: SettingValue] = [:]
        for (key, value) in defaults.dictionaryRepresentation() where key.hasPrefix("catav.") {
            if CFGetTypeID(value as CFTypeRef) == CFBooleanGetTypeID(), let on = value as? Bool {
                out[key] = .bool(on)
            } else if let n = value as? NSNumber, n.doubleValue.isFinite {
                out[key] = .number(n.doubleValue)
            }
        }
        return out
    }

    /// Each value as CatKit's store writes it: a Bool or a Double.
    private static func write(_ writes: [String: SettingValue], to defaults: UserDefaults) {
        for (key, value) in writes {
            switch value {
            case .bool(let b): defaults.set(b, forKey: key)
            case .number(let n): defaults.set(n, forKey: key)
            }
        }
    }
}

/// `catav_settings_load`'s reply.
struct StoredSettings: Decodable {
    let settings: ModuleSettings
    /// Keys to set: the legacy keys' copies.
    let writes: [String: SettingValue]
    let removes: [String]
}
