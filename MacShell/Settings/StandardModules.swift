import Foundation

// The standard catalog's modules the app names in code (`SleepModule()`, `PettingModule.purr`),
// mirrors of CatKit's under its names: their titles, options, previews and defaults are the
// catalog's, and their rules (bedtime, which senses to read) are the core's, asked through the
// bridge. Only what the app reads is here.

/// A module of the standard catalog named in code: everything but its id is the catalog's entry.
public protocol StandardModule: BehaviorModule {
    static var moduleID: ModuleID { get }
}

extension StandardModule {
    public var id: ModuleID { Self.moduleID }
    public var title: String { entry?.title ?? Self.moduleID.name }
    public var summary: String { entry?.summary ?? "" }
    public var switchable: Bool { entry?.switchable ?? true }
    public var enabledByDefault: Bool { entry?.enabledByDefault ?? true }
    public var settings: [SettingSpec] { entry?.settings ?? [] }
    public var previews: [BehaviorPreview] { entry?.previews ?? [] }

    private var entry: (any BehaviorModule)? { BehaviorCatalog.standard.module(Self.moduleID) }
}

extension SettingKey where Value == Bool {
    /// The standard catalog's option `name` of `module`, with its default there.
    static func standard(_ module: ModuleID, _ name: String) -> SettingKey<Bool> {
        let spec = BehaviorCatalog.standard.spec("\(module).\(name)")
        guard case .bool(let on)? = spec?.defaultValue else { return SettingKey(module, name, default: false) }
        return SettingKey(module, name, default: on)
    }
}

extension SettingKey where Value == Double {
    /// The standard catalog's option `name` of `module`, with its default there.
    static func standard(_ module: ModuleID, _ name: String) -> SettingKey<Double> {
        let spec = BehaviorCatalog.standard.spec("\(module).\(name)")
        guard case .number(let n)? = spec?.defaultValue else { return SettingKey(module, name, default: 0) }
        return SettingKey(module, name, default: n)
    }
}

/// Dozing off: drowsy when the person is away, asleep after a while (or on Nap Now), and the
/// startle or gentle wake.
public struct SleepModule: StandardModule {
    public static let moduleID = ModuleID.sleep
    public init() {}

    /// Seconds without input before the cat falls asleep; its default is the catalog's
    /// `sleepDelay`.
    public static let fallAsleepAfter = SettingKey<Double>(.sleep, "fallAsleepAfter", default: BehaviorCatalog.standard.sleepDelay)

    /// Whether it's bedtime at this minute of the day: Sleep on, Bedtime on, and inside From–To
    /// (which wraps past midnight when From is later than To). False for settings the core refuses.
    public static func isBedtime(_ settings: ModuleSettings, minuteOfDay m: Int) -> Bool {
        CoreQuery.isBedtime(settings, minuteOfDay: m)
    }
}

/// Being stroked: purring and kneading.
public struct PettingModule: StandardModule {
    public static let moduleID = ModuleID.petting
    public init() {}

    public static let purr = SettingKey<Bool>.standard(.petting, "purr")
    public static let purrVolume = SettingKey<Double>.standard(.petting, "purrVolume")
}

/// Christmas: a Santa hat and gentle snow, around Christmas or as the person chooses.
public struct ChristmasModule: StandardModule {
    public static let moduleID = ModuleID.christmas
    public init() {}

    /// 0 Around Christmas (Dec 20–26), 1 Holiday season (Dec 1 – Jan 15), 2 Always.
    public static let when = SettingKey<Double>.standard(.christmas, "when")
}

/// New Year in the cat's corner: garlands of lights around the keyboard, a knitted holiday scarf,
/// and on New Year's Eve fireworks, a countdown on the number row and a midnight finale.
public struct NewYearModule: StandardModule {
    public static let moduleID = ModuleID.newYear
    public init() {}

    /// 0 Around New Year (Dec 27 – Jan 7), 1 Holiday season (Dec 1 – Jan 15), 2 Always.
    public static let when = SettingKey<Double>.standard(.newYear, "when")
    /// 0 Combination, then the seven modes of a classic light-string controller.
    public static let lightMode = SettingKey<Double>.standard(.newYear, "lightMode")
}

/// The cat's keyboard backlit like a MacBook's: in sync with this Mac's keyboard backlight, off,
/// or at a brightness of the person's choosing.
public struct KeyboardBacklightModule: StandardModule {
    public static let moduleID = ModuleID.keyboardBacklight
    public init() {}

    /// 0: sync with the Mac; 1: off; 2: custom.
    public static let mode = SettingKey<Double>.standard(.keyboardBacklight, "mode")
    public static let brightness = SettingKey<Double>.standard(.keyboardBacklight, "brightness")

    /// Whether the app should read the Mac's backlight: the feature is on and set to Sync. False
    /// for settings the core refuses.
    public static func wantsReadings(_ settings: ModuleSettings) -> Bool {
        CoreQuery.sensesWanted(settings)?.backlight ?? false
    }

    /// Whether a new reading is worth sending: appearing, disappearing, or a change of more than
    /// 1 %. `old` is the last reading sent (`.none`: none yet).
    public static func shouldReport(old: Double??, new: Double?) -> Bool {
        CoreQuery.backlightShouldReport(old: old, new: new)
    }
}

/// Popcorn while the person watches a video.
public struct PopcornModule: StandardModule {
    public static let moduleID = ModuleID.popcorn
    public init() {}
}

/// Music: while a music app (or a browser, with no video and no call) plays, the cat bobs along
/// when it isn't typing; with headphones on, it closes its eyes and sways.
public struct MusicModule: StandardModule {
    public static let moduleID = ModuleID.music
    public init() {}
}

/// The laptop's battery: the cat droops when it runs low, flops when it's nearly empty, and perks
/// up when the charger goes in.
public struct BatteryModule: StandardModule {
    public static let moduleID = ModuleID.battery
    public init() {}
}

/// When the app watches for video: for Popcorn, and for Music (a browser playing a video isn't
/// music).
public enum VideoSense {
    /// False for settings the core refuses.
    public static func wanted(_ settings: ModuleSettings) -> Bool {
        CoreQuery.sensesWanted(settings)?.video ?? false
    }
}

extension AudioActivity {
    /// From the processes using audio now (bundle identifier, playing output, using input): which
    /// are playing sound, and whether any is using the microphone. `own` (Catav itself: the purr)
    /// is left out. Only the bundle identifiers are read, and nothing is kept.
    public static func classify(_ processes: [(bundleID: String, output: Bool, input: Bool)], own: String) -> AudioActivity {
        CoreQuery.classifyAudio(processes, own: own) ?? .none
    }
}
