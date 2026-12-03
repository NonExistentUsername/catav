import Foundation
import Testing
@testable import MacShell

// Differential tests: MacShell's settings, catalog and theme (on the Rust core) held to CatKit's,
// 1.0.0's Swift engine, by its recorded answers (`RecordedAnswers`):
// `Fixtures/SettingsBridgeTests.<test>.json`, and the preferences 1.0.0 wrote
// (`….storedSettingsReadAsCatKitReadsThem.plist`), which MacShell is given as they are. Each test
// checks it has every case the live comparison with CatKit had. A value is written as `stored`
// writes it: `b:true`, `n:1.5`.

@Suite struct SettingsBridgeTests {
    // MARK: - The catalog

    /// The catalog as Settings and the menu read it.
    struct Catalog: Codable, Equatable {
        struct Module: Codable, Equatable {
            var id, title, summary: String
            var switchable, enabledByDefault: Bool
            var settings: [Spec]
            var previews: [Preview]
        }

        struct Spec: Codable, Equatable {
            var module, name, storageKey, title: String
            var footnote: String?
            /// `SettingsBridgeTests.kind`.
            var kind: String
            var defaultValue: String
            var shownWhen: String?
            var shownWhenEquals: Equals?
        }

        struct Equals: Codable, Equatable {
            var name: String
            var value: Double
        }

        struct Preview: Codable, Equatable {
            var id, title, when: String
        }

        /// A typed key the app names in code.
        struct Key: Codable, Equatable {
            var module, name, storageKey, defaultValue: String
        }

        struct ModeText: Codable, Equatable {
            var mode, text: String
        }

        /// The modules Settings shows, in its order.
        var modules: [Module]
        /// The modules with a switch, by id, sorted.
        var switchable: [String]
        /// The menu's status line for every mode of the tree, and for one it doesn't know.
        var statusTexts: [ModeText]
        /// The modules the app names in code.
        var sleepID, sleepTitle: String
        var pettingStorageKeys: [String]
        var batteryEnabledByDefault: Bool
        var musicSummary: String
        var popcornPreviewIDs: [String]
        /// The typed keys the app names in code, by `<Module>.<key>`.
        var typedKeys: [String: Key]
        /// `BrainConfig().sleepDelay`.
        var sleepDelay: Double
    }

    @Test func catalogMatchesCatKit() throws {
        let old = try RecordedAnswers.load("SettingsBridgeTests.catalogMatchesCatKit", as: Catalog.self)
        #expect(old.modules.count == 16)
        #expect(old.modules.flatMap(\.settings).count == 32)
        #expect(old.modules.flatMap(\.previews).count == 42)
        #expect(old.statusTexts.count == 21)
        #expect(old.switchable.count == 16)
        #expect(old.typedKeys.count == 8)

        let new = Self.catalog(modes: old.statusTexts.map(\.mode))
        #expect(MacShell.BehaviorCatalog.standard.settingsOrder.count == 16)
        #expect(new.modules.map(\.id) == old.modules.map(\.id))
        for (n, o) in zip(new.modules, old.modules) {
            #expect(n.settings.count == o.settings.count, "\(o.id)")
            for (ns, os) in zip(n.settings, o.settings) {
                #expect(ns == os, "\(os.storageKey)")
            }
            #expect(n.previews == o.previews, "\(o.id)")
            #expect(n == o, "\(o.id)")
        }
        // Every switchable module (the core cat has no switch and no options).
        #expect(new.switchable == old.switchable)
        // The menu's status line, for every mode and one the tree doesn't know.
        for (n, o) in zip(new.statusTexts, old.statusTexts) {
            #expect(n == o)
        }
        #expect(old.statusTexts.last?.mode == "noSuchMode")
        #expect(MacShell.Mode.asleep.statusText == "Napping")

        // The modules and typed keys the app names in code.
        #expect(new.sleepID == old.sleepID)
        #expect(new.sleepTitle == old.sleepTitle)
        #expect(new.pettingStorageKeys == old.pettingStorageKeys)
        #expect(new.batteryEnabledByDefault == old.batteryEnabledByDefault)
        #expect(new.musicSummary == old.musicSummary)
        #expect(new.popcornPreviewIDs == old.popcornPreviewIDs)
        for (name, key) in old.typedKeys.sorted(by: { $0.key < $1.key }) {
            #expect(new.typedKeys[name] == key, "\(name)")
        }
        #expect(new.sleepDelay == old.sleepDelay)
        #expect(new == old)
        #expect(MacShell.BehaviorCatalog.standard.sleepDelay == 120)
    }

    // MARK: - The store

    struct Stored: Codable {
        struct Legacy: Codable {
            var old, new: String
            var isBool: Bool
        }

        /// The pre-phase-8 keys CatKit migrated.
        var legacyKeys: [Legacy]
        /// What CatKit's store read, after its migration.
        var values: [String: String]
        /// Every `catav.*` value after CatKit's migration (`stored`).
        var stored: [String: String]
        /// The theme CatKit read back.
        var theme: Theme
    }

    /// Review Focus 1, upgrading from 1.0.0: preferences CatKit wrote (every module key but the
    /// new homes of half the legacy keys, then all 10 legacy keys, one switch stored as a number
    /// and one number as a switch, as `defaults write` can, then a theme), read back by MacShell
    /// exactly as CatKit read them, and the legacy keys copied the same way.
    @Test func storedSettingsReadAsCatKitReadsThem() throws {
        let old = try RecordedAnswers.load("SettingsBridgeTests.storedSettingsReadAsCatKitReadsThem", as: Stored.self)
        let written = try Self.preferences("SettingsBridgeTests.storedSettingsReadAsCatKitReadsThem.plist")
        #expect(old.legacyKeys.count == 10)
        #expect(old.values.count == 50)
        #expect(old.stored.count == 61)
        #expect(written.count == 56)
        #expect(old.legacyKeys.allSatisfy { written[$0.old] != nil }, "1.0.0 left every legacy key")

        try Self.withDefaults { shell in
            for (key, value) in written { shell.set(value, forKey: key) }
            let new = MacShell.ModuleSettingsStore.load(from: shell)
            #expect(Self.values(new) == old.values)
            // The migration wrote what CatKit's wrote, of the same types.
            #expect(Self.stored(shell) == old.stored)
            #expect(Self.stored(shell)["catav.sleep.fallAsleepAfter"] == "n:100.0")
            #expect(Self.stored(shell)["catav.reactions.on"] == "b:false")
            #expect(Self.stored(shell)["catav.petting.purrVolume"] == "n:1.0")
            // Read twice, the same.
            #expect(Self.values(MacShell.ModuleSettingsStore.load(from: shell)) == old.values)

            let theme = try #require(shell.data(forKey: "catav.theme"))
            let read = try JSONDecoder().decode(MacShell.CatTheme.self, from: theme)
            #expect(Theme(read) == old.theme)
            #expect(read.fur == .calico && read.accessory == .bowTie && read.increaseContrast)
        }
        // Nothing stored: everything at its default, nothing written.
        try Self.withDefaults { shell in
            #expect(MacShell.ModuleSettingsStore.load(from: shell) == MacShell.ModuleSettings())
            #expect(Self.stored(shell).isEmpty)
        }
    }

    struct Saved: Codable {
        /// Every switch and option set away from its default (a place set, with its coordinates).
        var settings: [String: String]
        /// What CatKit's store wrote of them (`stored`).
        var stored: [String: String]
        /// What it wrote of the defaults.
        var storedDefaults: [String: String]
    }

    @Test func saveWritesWhatCatKitWrites() throws {
        let old = try RecordedAnswers.load("SettingsBridgeTests.saveWritesWhatCatKitWrites", as: Saved.self)
        #expect(old.settings.count == 50)
        #expect(old.stored.count == 50)
        try Self.withDefaults { shell in
            let new = Self.settings(old.settings)
            #expect(Self.values(new) == old.settings)
            MacShell.ModuleSettingsStore.save(new, to: shell)
            #expect(Self.stored(shell) == old.stored)
            #expect(Self.stored(shell).count == old.settings.count)
            #expect(Self.stored(shell)["catav.breakReminders.on"] == "b:true")
            #expect(Self.stored(shell)["catav.nightEyes.latitude"] == "n:48.9")
            // And they read back.
            #expect(MacShell.ModuleSettingsStore.load(from: shell) == new)
        }
        try Self.withDefaults { shell in
            MacShell.ModuleSettingsStore.save(MacShell.ModuleSettings(), to: shell)
            #expect(Self.stored(shell) == old.storedDefaults)
            #expect(old.storedDefaults.isEmpty)
        }
    }

    // MARK: - The settings value

    struct Shows: Codable {
        /// A module's settings with one option set (or none) and its switch on, off or unset.
        struct Case: Codable, Equatable {
            var module: String
            /// The option set, `<storageKey>=<value>`.
            var set: String?
            var on: Bool?
            var isOn, isOnByDefaultOff: Bool
            var values: [String: String]
            /// For each of the module's options, in its order: whether Settings shows it, and its value.
            var shows: [Bool]
            var options: [String]
        }

        /// An option forgotten as a place (`clearLocation`), from it set and, for a place, its
        /// coordinates.
        struct Clear: Codable, Equatable {
            var storageKey: String
            var before, after: [String: String]
        }

        struct TypedKeys: Codable, Equatable {
            /// Read before any is set.
            var purrVolume: Double
            var purr: Bool
            /// After setting purrVolume to 0.8 and purr on.
            var values: [String: String]
            var sleepOn, sleepOnAfterSwitchingOff: Bool
        }

        var cases: [Case]
        var clears: [Clear]
        var typedKeys: TypedKeys
    }

    @Test func showsIsOnAndClearLocationAgree() throws {
        let old = try RecordedAnswers.load("SettingsBridgeTests.showsIsOnAndClearLocationAgree", as: Shows.self)
        #expect(old.cases.count == 315)
        #expect(old.clears.count == 32)
        // Each toggle in both states and each choice at each of its values and one it doesn't list,
        // with the module's switch unset, off and on.
        let inputs = Self.showsInputs()
        #expect(inputs.count == old.cases.count)
        var compared = 0
        for (input, o) in zip(inputs, old.cases) {
            let m = input.module
            var c = MacShell.ModuleSettings()
            if let (spec, value) = input.set { c[spec: spec] = value }
            if let on = input.on { c.set(m.id, on: on) }
            let n = Shows.Case(module: m.id.name, set: input.set.map { "\($0.0.storageKey)=\(Self.typed($0.1))" }, on: input.on,
                               isOn: c.isOn(m), isOnByDefaultOff: c.isOn(m.id, default: false), values: Self.values(c),
                               shows: m.settings.map { c.shows($0, in: m.settings) },
                               options: m.settings.map { Self.typed(c[spec: $0]) })
            let what = "\(o.module) \(o.set ?? "nothing set") switch \(o.on.map { "\($0)" } ?? "unset")"
            #expect(n.module == o.module && n.set == o.set && n.on == o.on, "the inputs: \(what)")
            #expect(c == Self.settings(o.values), "\(what)")
            #expect(n.isOn == o.isOn && n.isOnByDefaultOff == o.isOnByDefaultOff, "\(what)")
            #expect(n.shows == o.shows, "\(what)")
            #expect(n.options == o.options, "\(what)")
            #expect(n == o, "\(what)")
            compared += o.shows.count
        }
        #expect(compared == 1134)

        // A set place, forgotten: no longer set, its coordinates zeroed; anything else is a no-op.
        let specs = MacShell.BehaviorCatalog.standard.settingsOrder.flatMap(\.settings)
        #expect(specs.map(\.storageKey) == old.clears.map(\.storageKey))
        for (spec, o) in zip(specs, old.clears) {
            var b = MacShell.ModuleSettings()
            b[spec: spec] = .bool(true)
            if case let .location(lat, lon) = spec.kind {
                b[lat] = 50.4
                b[lon] = 30.5
            }
            #expect(Self.values(b) == o.before, "\(o.storageKey)")
            var c = Self.settings(o.before)
            c.clearLocation(spec)
            #expect(Self.values(c) == o.after, "\(o.storageKey)")
        }

        // The typed keys read and write what CatKit's do.
        var c = MacShell.ModuleSettings()
        #expect(c[MacShell.PettingModule.purrVolume] == old.typedKeys.purrVolume)
        #expect(c[MacShell.PettingModule.purr] == old.typedKeys.purr)
        c[MacShell.PettingModule.purrVolume] = 0.8
        c[MacShell.PettingModule.purr] = true
        #expect(Self.values(c) == old.typedKeys.values)
        #expect(c.isOn(MacShell.SleepModule()) == old.typedKeys.sleepOn)
        c.set(.sleep, on: false)
        #expect(c.isOn(MacShell.SleepModule()) == old.typedKeys.sleepOnAfterSwitchingOff)
        var config = MacShell.BrainConfig()
        config.sleepDelay = 300
        #expect(config.modules[MacShell.SleepModule.fallAsleepAfter] == 300)
    }

    /// The cases `showsIsOnAndClearLocationAgree` asks about, in the catalog's order: for each
    /// module, nothing set, each toggle off and on, each choice at each value and at -7; each with
    /// the switch unset, off and on.
    static func showsInputs() -> [(module: any BehaviorModule, set: (SettingSpec, SettingValue)?, on: Bool?)] {
        var out: [(module: any BehaviorModule, set: (SettingSpec, SettingValue)?, on: Bool?)] = []
        for m in MacShell.BehaviorCatalog.standard.settingsOrder {
            var sets: [(SettingSpec, SettingValue)?] = [nil]
            for spec in m.settings {
                switch spec.kind {
                case .toggle: sets += [(spec, .bool(false)), (spec, .bool(true))]
                case .choice(let choices): sets += choices.map { (spec, .number($0.value)) } + [(spec, .number(-7))]
                default: break
                }
            }
            for set in sets {
                for on in [nil, false, true] as [Bool?] { out.append((m, set, on)) }
            }
        }
        return out
    }

    // MARK: - The theme

    /// A look, by its options' raw values.
    struct Theme: Codable, Equatable {
        var fur, eyes, accessory, keyboard: String
        var increaseContrast: Bool

        init(_ t: MacShell.CatTheme) {
            (fur, eyes, accessory, keyboard) = (t.fur.rawValue, t.eyes.rawValue, t.accessory.rawValue, t.keyboard.rawValue)
            increaseContrast = t.increaseContrast
        }
    }

    struct Themes: Codable {
        /// One of catsnap's 14 gallery looks, or one with Increase Contrast, and CatKit's JSON of it
        /// (`JSONEncoder`, sorted keys).
        struct Look: Codable {
            var theme: Theme
            var json: String
        }

        struct Option: Codable, Equatable {
            var raw, name: String
        }

        var gallery: [Look]
        var ink: Theme
        /// Each option's cases, in order, with their names.
        var fur, eyes, accessory, keyboard: [Option]
    }

    @Test func themeJSONRoundTripsCatKits() throws {
        let old = try RecordedAnswers.load("SettingsBridgeTests.themeJSONRoundTripsCatKits", as: Themes.self)
        #expect(old.gallery.count == 28)
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.sortedKeys]
        for look in old.gallery {
            let data = Data(look.json.utf8)
            let new = try JSONDecoder().decode(MacShell.CatTheme.self, from: data)
            #expect(Theme(new) == look.theme)
            // CatKit's bytes, so CatKit reads it back as the same look.
            #expect(try encoder.encode(new) == data)
            #expect(MacShell.CoreQuery.palette(new) != nil, "the core takes \(look.json)")
        }
        #expect(Theme(MacShell.CatTheme.ink) == old.ink)

        // The options, in CatKit's order, with its names.
        #expect(MacShell.FurColor.allCases.map { Themes.Option(raw: $0.rawValue, name: $0.displayName) } == old.fur)
        #expect(MacShell.EyeColor.allCases.map { Themes.Option(raw: $0.rawValue, name: $0.displayName) } == old.eyes)
        #expect(MacShell.Accessory.allCases.map { Themes.Option(raw: $0.rawValue, name: $0.displayName) } == old.accessory)
        #expect(MacShell.KeyboardFinish.allCases.map { Themes.Option(raw: $0.rawValue, name: $0.displayName) } == old.keyboard)
        #expect(!old.fur.isEmpty && !old.eyes.isEmpty && !old.accessory.isEmpty && !old.keyboard.isEmpty)
        #expect(MacShell.Accessory.bowTie.displayName == "Bow Tie")
    }

    /// A palette's colors as `[r, g, b, a]`.
    struct Palette: Codable, Equatable {
        var fur, patchA, patchB, iris, kbBody: [Double]
        /// The iris as a `CGColor`'s components.
        var irisComponents: [Double]?

        init(_ p: MacShell.CatPalette) {
            func rgba(_ c: MacShell.RGBA) -> [Double] { [c.r, c.g, c.b, c.a].map(Double.init) }
            (fur, patchA, patchB, iris, kbBody) = (rgba(p.fur), rgba(p.patchA), rgba(p.patchB), rgba(p.iris), rgba(p.kbBody))
            irisComponents = p.iris.cgColor.components?.map(Double.init)
        }
    }

    struct Palettes: Codable {
        struct Entry: Codable {
            /// The look, as CatKit's JSON.
            var theme: String
            var palette: Palette
        }

        var palettes: [Entry]
    }

    @Test func palettesMatchCatKit() throws {
        let old = try RecordedAnswers.load("SettingsBridgeTests.palettesMatchCatKit", as: Palettes.self)
        #expect(old.palettes.count == 28)
        for entry in old.palettes {
            let theme = try JSONDecoder().decode(MacShell.CatTheme.self, from: Data(entry.theme.utf8))
            let (n, o) = (Palette(theme.palette), entry.palette)
            #expect(n.fur == o.fur, "\(entry.theme)")
            #expect(n.patchA == o.patchA, "\(entry.theme)")
            #expect(n.patchB == o.patchB, "\(entry.theme)")
            #expect(n.iris == o.iris, "\(entry.theme)")
            #expect(n.kbBody == o.kbBody, "\(entry.theme)")
            #expect(n.irisComponents == o.irisComponents, "\(entry.theme)")
        }
        // The swatches Settings shows.
        let copper = MacShell.CatTheme(eyes: .copper).palette.iris
        #expect(copper == MacShell.RGBA(r: 0xDB / 255.0, g: 0x8F / 255.0, b: 0x45 / 255.0, a: 1))
    }

    // MARK: - Bedtime and the senses

    struct BedtimeAndSenses: Codable {
        /// Bedtime at each of `minutes`, `1` or `0`, for one set of changes.
        struct Bedtime: Codable {
            var changes: String
            var answers: String
        }

        struct Senses: Codable, Equatable {
            var changes: String
            var backlightWantsReadings, videoWanted, batteryOn, musicOn: Bool
        }

        struct Report: Codable, Equatable {
            var old, new: String
            var report: Bool
        }

        struct Audio: Codable, Equatable {
            var processes, own: String
            var musicApp, browser, microphone: Bool
        }

        var minutes: [Int]
        var bedtime: [Bedtime]
        var senses: [Senses]
        var shouldReport: [Report]
        var audio: [Audio]
    }

    @Test func bedtimeAndSensesAgree() throws {
        let old = try RecordedAnswers.load("SettingsBridgeTests.bedtimeAndSensesAgree", as: BedtimeAndSenses.self)
        #expect(old.minutes == Self.minutes)
        #expect(old.bedtime.count == 54)
        #expect(old.senses.count == 324)
        #expect(old.shouldReport.count == 30)
        #expect(old.audio.count == 15)

        // Bedtime over a day (and past its ends), for Sleep and Bedtime on, off and unset and
        // From–To windows that don't wrap, wrap, are empty or fractional.
        let configs = Self.bedtimeConfigs()
        #expect(configs.count == old.bedtime.count)
        var mismatches: [String] = []
        var compared = 0
        for (changes, o) in zip(configs, old.bedtime) {
            #expect(Self.describe(changes) == o.changes, "the inputs")
            #expect(o.answers.count == Self.minutes.count)
            let new = Self.settings(changes)
            for (m, a) in zip(Self.minutes, o.answers) {
                let b = MacShell.SleepModule.isBedtime(new, minuteOfDay: m)
                if b != (a == "1") { mismatches.append("\(o.changes) at \(m): \(a) vs \(b)") }
                compared += 1
            }
        }
        #expect(mismatches.isEmpty, "\(mismatches.prefix(5))")
        #expect(compared == 7560)

        // What the senses read, for every combination of the switches and modes they look at.
        let senses = Self.senseConfigs()
        #expect(senses.count == old.senses.count)
        for (changes, o) in zip(senses, old.senses) {
            let new = Self.settings(changes)
            let n = BedtimeAndSenses.Senses(changes: Self.describe(changes),
                                            backlightWantsReadings: MacShell.KeyboardBacklightModule.wantsReadings(new),
                                            videoWanted: MacShell.VideoSense.wanted(new), batteryOn: new.isOn(MacShell.BatteryModule()),
                                            musicOn: new.isOn(MacShell.MusicModule()))
            #expect(n == o)
            let wanted = MacShell.CoreQuery.sensesWanted(new)
            #expect(wanted?.battery == o.batteryOn, "\(o.changes)")
            #expect(wanted?.music == o.musicOn, "\(o.changes)")
        }

        // When a backlight reading is sent.
        let reports = Self.reportCases()
        #expect(reports.count == old.shouldReport.count)
        for ((before, after), o) in zip(reports, old.shouldReport) {
            #expect(BedtimeAndSenses.Report(old: String(describing: before), new: String(describing: after),
                                            report: MacShell.KeyboardBacklightModule.shouldReport(old: before, new: after)) == o)
        }

        // Which kinds of apps play sound.
        let audio = Self.audioCases()
        #expect(audio.count == old.audio.count)
        for ((processes, own), o) in zip(audio, old.audio) {
            let b = MacShell.AudioActivity.classify(processes, own: own)
            #expect(BedtimeAndSenses.Audio(processes: "\(processes)", own: own, musicApp: b.musicApp, browser: b.browser,
                                           microphone: b.microphone) == o)
        }
    }

    static let minutes = Array(stride(from: -5, through: 1445, by: 11)) + [0, 359, 360, 1379, 1380, 1439, .min, .max]

    /// Sleep and Bedtime unset, off and on, and bedtime windows (none set, or From–To).
    static func bedtimeConfigs() -> [[Change]] {
        let windows: [(Double, Double)?] = [nil, (540, 1020), (1380, 360), (600, 600), (90.7, 30.2), (0, 1440)]
        var out: [[Change]] = []
        for sleep in [nil, false, true] as [Bool?] {
            for bedtime in [nil, false, true] as [Bool?] {
                for window in windows {
                    var changes: [Change] = []
                    if let sleep { changes.append(.on("sleep", sleep)) }
                    if let bedtime { changes.append(.flag("sleep.bedtime", bedtime)) }
                    if let window {
                        changes += [.option("sleep.bedtimeStart", window.0), .option("sleep.bedtimeEnd", window.1)]
                    }
                    out.append(changes)
                }
            }
        }
        return out
    }

    /// The backlight's switch and mode, popcorn, music and battery, each unset or set.
    static func senseConfigs() -> [[Change]] {
        var out: [[Change]] = []
        for backlight in [nil, false, true] as [Bool?] {
            for mode in [nil, 0.0, 1.0, 2.0] as [Double?] {
                for popcorn in [nil, false, true] as [Bool?] {
                    for music in [nil, false, true] as [Bool?] {
                        for battery in [nil, false, true] as [Bool?] {
                            var changes: [Change] = []
                            if let backlight { changes.append(.on("keyboardBacklight", backlight)) }
                            if let mode { changes.append(.option("keyboardBacklight.mode", mode)) }
                            if let popcorn { changes.append(.on("popcorn", popcorn)) }
                            if let music { changes.append(.on("music", music)) }
                            if let battery { changes.append(.on("battery", battery)) }
                            out.append(changes)
                        }
                    }
                }
            }
        }
        return out
    }

    /// A backlight reading before (none yet, or none) and after.
    static func reportCases() -> [(Double??, Double?)] {
        let olds: [Double??] = [.none, .some(nil), .some(0), .some(0.5), .some(1)]
        let news: [Double?] = [nil, 0, 0.5, 0.505, 0.52, 1]
        return olds.flatMap { old in news.map { (old, $0) } }
    }

    /// The apps playing or recording sound, and the app's own bundle id.
    static func audioCases() -> [([(bundleID: String, output: Bool, input: Bool)], String)] {
        let lists: [[(bundleID: String, output: Bool, input: Bool)]] = [
            [],
            [("com.spotify.client", true, false)],
            [("com.spotify.client", false, false), ("com.apple.WebKit.GPU.0", true, false)],
            [("com.google.Chrome.helper", true, true), ("us.zoom.xos", false, true)],
            [("app.catav.Catav", true, true), ("com.apple.Music", true, false), ("org.example", true, true)],
        ]
        return lists.flatMap { list in ["", "app.catav.Catav", "com.spotify.client"].map { (list, $0) } }
    }

    // MARK: - Helpers

    /// One setting: a switch by module id, a number or flag by storage key.
    enum Change: CustomStringConvertible {
        case on(String, Bool)
        case option(String, Double)
        case flag(String, Bool)

        var description: String {
            switch self {
            case let .on(k, v): "\(k)=\(v)"
            case let .option(k, v): "\(k)=\(v)"
            case let .flag(k, v): "\(k)=\(v)"
            }
        }
    }

    static func describe(_ changes: [Change]) -> String { "[" + changes.map(\.description).joined(separator: ", ") + "]" }

    static func settings(_ changes: [Change]) -> MacShell.ModuleSettings {
        var s = MacShell.ModuleSettings()
        for change in changes {
            switch change {
            case let .on(id, on):
                s.set(MacShell.ModuleID(id), on: on)
            case let .option(key, n):
                let (m, name) = split(key)
                s[MacShell.SettingKey<Double>(MacShell.ModuleID(m), name, default: 0)] = n
            case let .flag(key, b):
                let (m, name) = split(key)
                s[MacShell.SettingKey<Bool>(MacShell.ModuleID(m), name, default: false)] = b
            }
        }
        return s
    }

    /// Recorded values (`typed`, by key), set the same way: a switch by module id, an option by its
    /// storage key.
    static func settings(_ values: [String: String]) -> MacShell.ModuleSettings {
        settings(values.sorted { $0.key < $1.key }.map { key, typed in
            switch value(typed) {
            case .bool(let b): key.contains(".") ? .flag(key, b) : .on(key, b)
            case .number(let n): .option(key, n)
            }
        })
    }

    static func split(_ key: String) -> (String, String) {
        let parts = key.split(separator: ".", maxSplits: 1).map(String.init)
        return (parts[0], parts[1])
    }

    /// A value as `stored` writes it: `b:true`, `n:1.5`.
    static func typed(_ v: MacShell.SettingValue) -> String {
        switch v {
        case .bool(let b): "b:\(b)"
        case .number(let n): "n:\(n)"
        }
    }

    static func value(_ typed: String) -> MacShell.SettingValue {
        let (kind, text) = (typed.prefix(2), typed.dropFirst(2))
        return kind == "b:" ? .bool(text == "true") : .number(Double(text) ?? .nan)
    }

    static func values(_ s: MacShell.ModuleSettings) -> [String: String] {
        Dictionary(uniqueKeysWithValues: s.entries.map { ($0.key, typed($0.value)) })
    }

    static func kind(_ k: MacShell.SettingKind) -> String {
        switch k {
        case .toggle: "toggle"
        case .choice(let c): "choice " + c.map { "\($0.label)=\($0.value)" }.joined(separator: ", ")
        case .slider(let r): "slider \(r.lowerBound)...\(r.upperBound)"
        case .timeOfDay: "timeOfDay"
        case let .location(lat, lon): "location \(lat.storageKey) \(lat.defaultValue) \(lon.storageKey) \(lon.defaultValue)"
        }
    }

    /// MacShell's catalog as `catalogMatchesCatKit` records it, with the status lines of `modes`.
    static func catalog(modes: [String]) -> Catalog {
        let standard = MacShell.BehaviorCatalog.standard
        return Catalog(
            modules: standard.settingsOrder.map(Catalog.Module.init),
            switchable: standard.modules.map(\.id.name).sorted(),
            statusTexts: modes.map { Catalog.ModeText(mode: $0, text: MacShell.Mode($0).statusText) },
            sleepID: MacShell.SleepModule().id.name, sleepTitle: MacShell.SleepModule().title,
            pettingStorageKeys: MacShell.PettingModule().settings.map(\.storageKey),
            batteryEnabledByDefault: MacShell.BatteryModule().enabledByDefault,
            musicSummary: MacShell.MusicModule().summary,
            popcornPreviewIDs: MacShell.PopcornModule().previews.map(\.id),
            typedKeys: [
                "PettingModule.purr": .init(MacShell.PettingModule.purr),
                "PettingModule.purrVolume": .init(MacShell.PettingModule.purrVolume),
                "ChristmasModule.when": .init(MacShell.ChristmasModule.when),
                "NewYearModule.when": .init(MacShell.NewYearModule.when),
                "NewYearModule.lightMode": .init(MacShell.NewYearModule.lightMode),
                "KeyboardBacklightModule.mode": .init(MacShell.KeyboardBacklightModule.mode),
                "KeyboardBacklightModule.brightness": .init(MacShell.KeyboardBacklightModule.brightness),
                "SleepModule.fallAsleepAfter": .init(MacShell.SleepModule.fallAsleepAfter),
            ],
            sleepDelay: MacShell.BrainConfig().sleepDelay)
    }

    /// One throwaway preferences domain, removed after.
    static func withDefaults(_ body: (UserDefaults) throws -> Void) throws {
        let name = "catav.tests.\(UUID().uuidString)"
        let d = try #require(UserDefaults(suiteName: name))
        defer { UserDefaults.standard.removePersistentDomain(forName: name) }
        try body(d)
    }

    /// A recorded preferences domain (a property list), its values with their types.
    static func preferences(_ file: String) throws -> [String: Any] {
        let list = try PropertyListSerialization.propertyList(from: RecordedAnswers.data(file), format: nil)
        return try #require(list as? [String: Any])
    }

    /// Every `catav.*` value stored, with its type: `b:` a switch, `n:` a number, `d:` data.
    static func stored(_ d: UserDefaults) -> [String: String] {
        var out: [String: String] = [:]
        for (key, value) in d.dictionaryRepresentation() where key.hasPrefix("catav.") {
            if CFGetTypeID(value as CFTypeRef) == CFBooleanGetTypeID() {
                out[key] = "b:\(value as! Bool)"
            } else if let n = value as? NSNumber {
                out[key] = "n:\(n.doubleValue)"
            } else if let data = value as? Data {
                out[key] = "d:\(data.base64EncodedString())"
            } else {
                out[key] = "?:\(value)"
            }
        }
        return out
    }
}

extension SettingsBridgeTests.Catalog.Module {
    init(_ m: any MacShell.BehaviorModule) {
        self.init(id: m.id.name, title: m.title, summary: m.summary, switchable: m.switchable, enabledByDefault: m.enabledByDefault,
                  settings: m.settings.map(SettingsBridgeTests.Catalog.Spec.init),
                  previews: m.previews.map { .init(id: $0.id, title: $0.title, when: $0.when) })
    }
}

extension SettingsBridgeTests.Catalog.Spec {
    init(_ s: MacShell.SettingSpec) {
        self.init(module: s.module.name, name: s.name, storageKey: s.storageKey, title: s.title, footnote: s.footnote,
                  kind: SettingsBridgeTests.kind(s.kind), defaultValue: SettingsBridgeTests.typed(s.defaultValue),
                  shownWhen: s.shownWhen, shownWhenEquals: s.shownWhenEquals.map { .init(name: $0.name, value: $0.value) })
    }
}

extension SettingsBridgeTests.Catalog.Key {
    init(_ k: MacShell.SettingKey<Bool>) {
        self.init(module: k.module.name, name: k.name, storageKey: k.storageKey, defaultValue: "b:\(k.defaultValue)")
    }

    init(_ k: MacShell.SettingKey<Double>) {
        self.init(module: k.module.name, name: k.name, storageKey: k.storageKey, defaultValue: "n:\(k.defaultValue)")
    }
}
