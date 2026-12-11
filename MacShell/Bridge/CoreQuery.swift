import CCatav
import CoreGraphics
import Foundation
import Synchronization

/// The core's queries that need no cat (the contract's "Instance-free JSON queries"): JSON in
/// and out, decoded here. Each is pure: any thread may ask. A refused input (a settings key the
/// catalog doesn't have, a number out of range) gives nil, or false.
///
/// The catalog and theme, the settings store, bedtime, the senses, demo typing's keys, the
/// keyboard's tables, and placement.
enum CoreQuery {
    /// The standard catalog: the features in Settings' order, the status lines, Sleep's default.
    static func catalog() -> BehaviorCatalog? {
        let reply = catav_catalog_json()
        #if DEBUG
        CallLog.record("catav_catalog_json", [], .string(CallLog.text(reply)))
        #endif
        return (BridgeJSON.decode(reply) as CatalogJSON?)?.catalog
    }

    /// Every look option, in Settings' order, with its name.
    static func themeOptions() -> ThemeOptions? {
        let reply = catav_theme_options_json()
        #if DEBUG
        CallLog.record("catav_theme_options_json", [], .string(CallLog.text(reply)))
        #endif
        return BridgeJSON.decode(reply)
    }

    /// The swatch colors of `theme`.
    static func palette(_ theme: CatTheme) -> CatPalette? {
        guard let json = BridgeJSON.string(theme) else { return nil }
        let reply = catav_theme_palette_json(json)
        #if DEBUG
        CallLog.record("catav_theme_palette_json", [.string(json)], .string(CallLog.text(reply)))
        #endif
        return BridgeJSON.decode(reply)
    }

    /// The settings stored in `snapshot` (every `catav.*` Bool or number), the legacy keys
    /// migrated, with the writes and removes that brings to the preferences.
    static func loadSettings(_ snapshot: [String: SettingValue]) -> StoredSettings? {
        guard let json = BridgeJSON.string(snapshot) else { return nil }
        let reply = catav_settings_load(json)
        #if DEBUG
        CallLog.record("catav_settings_load", [.string(json)], .string(CallLog.text(reply)))
        #endif
        return BridgeJSON.decode(reply)
    }

    /// What storing `settings` writes, by preferences key.
    static func saveSettings(_ settings: ModuleSettings) -> [String: SettingValue]? {
        struct Saved: Decodable { let writes: [String: SettingValue] }
        guard let json = BridgeJSON.string(settings) else { return nil }
        let reply = catav_settings_save(json)
        #if DEBUG
        CallLog.record("catav_settings_save", [.string(json)], .string(CallLog.text(reply)))
        #endif
        return (BridgeJSON.decode(reply) as Saved?)?.writes
    }

    static func isBedtime(_ settings: ModuleSettings, minuteOfDay m: Int) -> Bool {
        guard let json = BridgeJSON.string(settings) else { return false }
        let minute = Int32(clamping: m)
        let bedtime = catav_is_bedtime(json, minute)
        #if DEBUG
        CallLog.record("catav_is_bedtime", [.string(json), .int(Int64(minute))], .bool(bedtime))
        #endif
        return bedtime
    }

    /// Which senses the settings want read ("on screen" is the caller's).
    struct SensesWanted: Decodable, Equatable {
        let backlight: Bool
        let video: Bool
        let battery: Bool
        let music: Bool
    }

    /// Remembers the core's last reply to `sensesWanted`, keyed by the settings asked about (a
    /// refusal is a reply too). `SenseLoop` asks every 0.5 s and the settings seldom change, so
    /// an equal value costs no bridge call. `ask` is the call to the core (a closure so tests can
    /// count it).
    final class SensesWantedCache: Sendable {
        private struct Last {
            var settings: ModuleSettings?
            var reply: SensesWanted?
        }

        private let last = Mutex(Last())
        private let ask: @Sendable (ModuleSettings) -> SensesWanted?

        init(ask: @escaping @Sendable (ModuleSettings) -> SensesWanted?) { self.ask = ask }

        func callAsFunction(_ settings: ModuleSettings) -> SensesWanted? {
            last.withLock { last in
                if last.settings == settings { return last.reply }
                let reply = ask(settings)
                last = Last(settings: settings, reply: reply)
                return reply
            }
        }
    }

    private static let sensesWantedCache = SensesWantedCache { settings in
        guard let json = BridgeJSON.string(settings) else { return nil }
        let reply = catav_senses_wanted(json)
        #if DEBUG
        CallLog.record("catav_senses_wanted", [.string(json)], .string(CallLog.text(reply)))
        #endif
        return BridgeJSON.decode(reply)
    }

    static func sensesWanted(_ settings: ModuleSettings) -> SensesWanted? { sensesWantedCache(settings) }

    // MARK: - Demo typing

    /// The US key code demo typing presses for `ch` (`DemoKeys`, in the core), or nil: a character
    /// of more than one scalar has none.
    static func demoKeyCode(_ ch: Character) -> KeyCode? {
        let scalars = ch.unicodeScalars
        guard scalars.count == 1, let scalar = scalars.first else { return nil }
        let code = catav_demo_key_code(scalar.value)
        #if DEBUG
        CallLog.record("catav_demo_key_code", [.int(Int64(scalar.value))], .int(Int64(code)))
        #endif
        return KeyCode(exactly: code)
    }

    // MARK: - Keyboard

    /// A layout's keys and the US labels, decoded.
    struct KeyboardTables: Sendable {
        let keys: [KeyCap]
        let usLabels: [KeyCode: String]
    }

    private static let keyboards = Mutex<[PhysicalLayout: KeyboardTables]>([:])

    /// The keys of `layout` and the US labels (`catav_keyboard_json`); static, so asked once per
    /// layout for the life of the process. nil if the core refuses.
    static func keyboard(_ layout: PhysicalLayout) -> KeyboardTables? {
        keyboards.withLock { cache in
            if let hit = cache[layout] { return hit }
            struct Key: Decodable {
                let code: UInt16
                let role: String
                let symbol: String?
            }
            struct Tables: Decodable {
                let keys: [Key]
                let usLabels: [String: String]
            }
            let code: UInt8 = switch layout {
            case .ansi: 0
            case .iso: 1
            case .jis: 2
            }
            let reply = catav_keyboard_json(code)
            #if DEBUG
            CallLog.record("catav_keyboard_json", [.int(Int64(code))], .string(CallLog.text(reply)))
            #endif
            guard let t: Tables = BridgeJSON.decode(reply) else { return nil }
            var keys: [KeyCap] = []
            for k in t.keys {
                guard let role = KeyRole(name: k.role) else { return nil }
                keys.append(KeyCap(code: k.code, role: role, symbol: k.symbol))
            }
            var labels: [KeyCode: String] = [:]
            for (code, label) in t.usLabels {
                guard let c = KeyCode(code) else { return nil }
                labels[c] = label
            }
            let tables = KeyboardTables(keys: keys, usLabels: labels)
            cache[layout] = tables
            return tables
        }
    }

    /// `old`: the last reading sent (`.none`: none yet; `.some(nil)`: no reading).
    static func backlightShouldReport(old: Double??, new: Double?) -> Bool {
        let (state, last): (UInt8, Double) = switch old {
        case .none: (0, 0)
        case .some(.none): (1, 0)
        case .some(.some(let level)): (2, level)
        }
        let report = catav_backlight_should_report(state, last, new != nil, new ?? 0)
        #if DEBUG
        CallLog.record("catav_backlight_should_report", [.int(Int64(state)), .double(last), .bool(new != nil), .double(new ?? 0)], .bool(report))
        #endif
        return report
    }

    static func classifyAudio(_ processes: [(bundleID: String, output: Bool, input: Bool)], own: String) -> AudioActivity? {
        struct Process: Encodable {
            let bundleID: String
            let output: Bool
            let input: Bool
        }
        struct Activity: Decodable {
            let musicApp: Bool
            let browser: Bool
            let microphone: Bool
        }
        guard let json = BridgeJSON.string(processes.map { Process(bundleID: $0.bundleID, output: $0.output, input: $0.input) }) else { return nil }
        let reply = catav_audio_classify(json, own)
        #if DEBUG
        CallLog.record("catav_audio_classify", [.string(json), .string(own)], .string(CallLog.text(reply)))
        #endif
        guard let a: Activity = BridgeJSON.decode(reply) else { return nil }
        return AudioActivity(musicApp: a.musicApp, browser: a.browser, microphone: a.microphone)
    }

    // MARK: - Placement

    /// The anchor of a window at `frame` on a display whose visible frame is `visible`.
    static func anchor(for frame: CGRect, on visible: CGRect, displayID: UInt32) -> CornerAnchor? {
        struct Request: Encodable {
            var op = "anchor"
            let frame, visible: CGRect
            let displayID: UInt32
        }
        return place(Request(frame: frame, visible: visible, displayID: displayID))
    }

    static func frame(for anchor: CornerAnchor, size: CGSize, visibleFrames: [UInt32: CGRect], mainID: UInt32) -> CGRect? {
        struct Request: Encodable {
            var op = "frame"
            let anchor: CornerAnchor
            let size: CGSize
            let visibleFrames: [String: CGRect]
            let mainID: UInt32
        }
        return place(Request(anchor: anchor, size: size, visibleFrames: frames(visibleFrames), mainID: mainID))
    }

    static func clamp(_ rect: CGRect, into bounds: CGRect) -> CGRect? {
        struct Request: Encodable {
            var op = "clamp"
            let rect, bounds: CGRect
        }
        return place(Request(rect: rect, bounds: bounds))
    }

    /// `.some(nil)` when no display is attached.
    static func targetFrame(anchor: CornerAnchor?, size: CGSize, visibleFrames: [UInt32: CGRect],
                            mainID: UInt32?, preferredID: UInt32?) -> CGRect?? {
        struct Request: Encodable {
            var op = "targetFrame"
            let anchor: CornerAnchor?
            let size: CGSize
            let visibleFrames: [String: CGRect]
            let mainID, preferredID: UInt32?
        }
        return place(Request(anchor: anchor, size: size, visibleFrames: frames(visibleFrames), mainID: mainID, preferredID: preferredID))
    }

    static func defaultFrame(size: CGSize, mainVisible: CGRect) -> CGRect? {
        struct Request: Encodable {
            var op = "defaultFrame"
            let size: CGSize
            let mainVisible: CGRect
        }
        return place(Request(size: size, mainVisible: mainVisible))
    }

    static func isFullScreen(appWindowBounds: [CGRect], screenFrame: CGRect) -> Bool? {
        struct Request: Encodable {
            var op = "isFullScreen"
            let appWindowBounds: [CGRect]
            let screenFrame: CGRect
        }
        return place(Request(appWindowBounds: appWindowBounds, screenFrame: screenFrame))
    }

    /// `catav_placement`'s reply.
    private struct Placed<Result: Decodable>: Decodable {
        let result: Result
    }

    /// The core's answer to a placement request (`{"op", …the arguments}`, geometry in its
    /// `Codable` forms); nil if it can't be encoded (a number that isn't finite) or the core
    /// refuses it (a number beyond ±1e9).
    private static func place<Result: Decodable>(_ request: some Encodable) -> Result? {
        guard let json = BridgeJSON.string(request) else { return nil }
        let reply = catav_placement(json)
        #if DEBUG
        CallLog.record("catav_placement", [.string(json)], .string(CallLog.text(reply)))
        #endif
        return (BridgeJSON.decode(reply) as Placed<Result>?)?.result
    }

    /// The displays' frames by display id in decimal (a `UInt32`-keyed dictionary encodes as a list).
    private static func frames(_ byID: [UInt32: CGRect]) -> [String: CGRect] {
        Dictionary(uniqueKeysWithValues: byID.map { (String($0.key), $0.value) })
    }
}
