import Foundation

// The part of the behavior catalog that Settings and the menu read: modules, catalog and
// previews, under the names 1.0.0 used. The core
// owns the catalog; `catav_catalog_json` hands over a flat copy of what Settings shows (the
// modules' parts, which hold closures, stay in the core), read once.

/// Names a behavior module (stable: it also prefixes the module's stored settings).
public struct ModuleID: Hashable, Sendable, CustomStringConvertible {
    public let name: String
    public init(_ name: String) { self.name = name }
    public var description: String { name }

    /// The cat itself; always on.
    public static let core = ModuleID("core")
    public static let sleep = ModuleID("sleep")
    public static let routines = ModuleID("routines")
    public static let welcomeBack = ModuleID("welcomeBack")
    public static let idleLife = ModuleID("idleLife")
    public static let petting = ModuleID("petting")
    public static let reactions = ModuleID("reactions")
    public static let dozing = ModuleID("dozing")
    public static let breakReminders = ModuleID("breakReminders")
    public static let popcorn = ModuleID("popcorn")
    public static let headphones = ModuleID("headphones")
    public static let music = ModuleID("music")
    public static let battery = ModuleID("battery")
    public static let keyboardBacklight = ModuleID("keyboardBacklight")
    public static let nightEyes = ModuleID("nightEyes")
    public static let christmas = ModuleID("christmas")
    public static let newYear = ModuleID("newYear")
}

/// A scene Settings can play to show a feature (a ▶ beside it): what Settings shows of it. The
/// scene itself stays in the core, played by module and preview id.
public struct BehaviorPreview: Sendable, Identifiable, Equatable, Decodable {
    /// Unique within its module.
    public let id: String
    public let title: String
    /// When it happens in real life, one line.
    public let when: String
}

/// One feature of the cat, as Settings shows it: its switch, options and previews. The parts it
/// registers (modes, activities, senses, props, layers) are the core's.
public protocol BehaviorModule: Sendable {
    var id: ModuleID { get }
    var title: String { get }
    /// One line for Settings.
    var summary: String { get }
    /// Whether the person can turn it off (false only for core).
    var switchable: Bool { get }
    var enabledByDefault: Bool { get }
    /// Its options, in the order Settings shows them; their values reach the cat in
    /// `BrainConfig.modules`.
    var settings: [SettingSpec] { get }
    /// Scenes Settings can play to show the feature (a ▶ beside it), in the order shown.
    var previews: [BehaviorPreview] { get }
}

/// A module as the core's catalog describes it.
struct CatalogModule: BehaviorModule {
    let id: ModuleID
    let title: String
    let summary: String
    let switchable: Bool
    let enabledByDefault: Bool
    let settings: [SettingSpec]
    let previews: [BehaviorPreview]
}

/// The cat's features as Settings and the menu read them, from the core's standard catalog.
public struct BehaviorCatalog: Sendable {
    /// The switchable features in the order Settings › Behavior shows them: the absent cat (sleep,
    /// routines), the cat with you, the scene, then the seasons.
    public let settingsOrder: [any BehaviorModule]
    /// Each mode's status line, by mode name (`Mode.statusText`).
    let statusTexts: [String: String]
    /// Sleep's "Fall asleep after" default, in seconds (`BrainConfig.sleepDelay`).
    let sleepDelay: TimeInterval

    /// The features with a switch, in Settings' order (the core's own list has the core cat too, in the
    /// catalog's order; it has no switch and no options, and the store needs no list).
    public var modules: [any BehaviorModule] { settingsOrder }

    /// The cat as it ships. If the core's catalog can't be read it is empty, which stops a Debug build (an assertion) and fails `CatalogDecodeTests`.
    public static let standard: BehaviorCatalog = {
        guard let catalog = CoreQuery.catalog() else {
            assertionFailure("The core's catalog (catav_catalog_json) didn't decode")
            return BehaviorCatalog(settingsOrder: [], statusTexts: [:], sleepDelay: 0)
        }
        return catalog
    }()

    /// The feature with this id.
    func module(_ id: ModuleID) -> (any BehaviorModule)? { settingsOrder.first { $0.id == id } }

    /// The option stored under `storageKey` ("module.name").
    func spec(_ storageKey: String) -> SettingSpec? {
        for m in settingsOrder {
            if let spec = m.settings.first(where: { $0.storageKey == storageKey }) { return spec }
        }
        return nil
    }

    /// The menu's status line for `mode`; a mode the tree doesn't know shows the root's.
    func statusText(_ mode: Mode) -> String { statusTexts[mode.name] ?? statusTexts[Mode.cat.name] ?? "" }
}

// MARK: - The catalog's JSON (`catav_catalog_json`)

/// `{"modules":[Module…],"statusText":{"<mode>":"…"},"sleepDelay":number}`.
struct CatalogJSON: Decodable {
    fileprivate let modules: [ModuleJSON]
    fileprivate let statusText: [String: String]
    fileprivate let sleepDelay: Double

    var catalog: BehaviorCatalog {
        BehaviorCatalog(settingsOrder: modules.map(\.module), statusTexts: statusText, sleepDelay: sleepDelay)
    }
}

/// A `Module`: `{"id","title","summary","switchable","enabledByDefault","settings","previews"}`.
fileprivate struct ModuleJSON: Decodable {
    let id: String
    let title: String
    let summary: String
    let switchable: Bool
    let enabledByDefault: Bool
    let settings: [SpecJSON]
    let previews: [BehaviorPreview]

    var module: CatalogModule {
        CatalogModule(id: ModuleID(id), title: title, summary: summary, switchable: switchable,
                      enabledByDefault: enabledByDefault, settings: settings.map(\.spec), previews: previews)
    }
}

/// A `Spec`: `{"storageKey","title","footnote"?,"kind","default","shownWhen"?,"shownWhenEquals"?:
/// [name,value]}`, its kind `{"toggle":{}}`, `{"choice":[[title,value]…]}`, `{"slider":[min,max]}`,
/// `{"timeOfDay":{}}` or `{"location":{"latitude":key,"longitude":key}}`.
fileprivate struct SpecJSON: Decodable {
    let spec: SettingSpec

    private enum Keys: String, CodingKey { case storageKey, title, footnote, kind, `default`, shownWhen, shownWhenEquals }
    private enum Kinds: String, CodingKey { case toggle, choice, slider, timeOfDay, location }
    private enum Place: String, CodingKey { case latitude, longitude }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Keys.self)
        let storageKey = try c.decode(String.self, forKey: .storageKey)
        guard let key = SettingKey(storageKey: storageKey, default: 0.0) else {
            throw DecodingError.dataCorruptedError(forKey: .storageKey, in: c, debugDescription: "not module.name")
        }
        var equals: (name: String, value: Double)?
        if c.contains(.shownWhenEquals) {
            var pair = try c.nestedUnkeyedContainer(forKey: .shownWhenEquals)
            equals = (try pair.decode(String.self), try pair.decode(Double.self))
        }
        spec = SettingSpec(module: key.module, name: key.name, storageKey: storageKey,
                           title: try c.decode(String.self, forKey: .title),
                           footnote: try c.decodeIfPresent(String.self, forKey: .footnote),
                           kind: try Self.kind(c.nestedContainer(keyedBy: Kinds.self, forKey: .kind)),
                           defaultValue: try c.decode(SettingValue.self, forKey: .default),
                           shownWhen: try c.decodeIfPresent(String.self, forKey: .shownWhen),
                           shownWhenEquals: equals)
    }

    private static func kind(_ k: KeyedDecodingContainer<Kinds>) throws -> SettingKind {
        if k.contains(.toggle) { return .toggle }
        if k.contains(.timeOfDay) { return .timeOfDay }
        if k.contains(.slider) {
            let range = try k.decode([Double].self, forKey: .slider)
            guard range.count == 2, range[0] <= range[1] else {
                throw DecodingError.dataCorruptedError(forKey: .slider, in: k, debugDescription: "not [min, max]")
            }
            return .slider(range[0]...range[1])
        }
        if k.contains(.choice) {
            var list = try k.nestedUnkeyedContainer(forKey: .choice)
            var choices: [(label: String, value: Double)] = []
            while !list.isAtEnd {
                var pair = try list.nestedUnkeyedContainer()
                choices.append((try pair.decode(String.self), try pair.decode(Double.self)))
            }
            return .choice(choices)
        }
        let place = try k.nestedContainer(keyedBy: Place.self, forKey: .location)
        // A place's coordinates are 0 until set, as the core's keys.
        func coordinate(_ key: Place) throws -> SettingKey<Double> {
            guard let k = SettingKey(storageKey: try place.decode(String.self, forKey: key), default: 0.0) else {
                throw DecodingError.dataCorruptedError(forKey: key, in: place, debugDescription: "not module.name")
            }
            return k
        }
        return .location(latitude: try coordinate(.latitude), longitude: try coordinate(.longitude))
    }
}
