import Foundation
import Testing
@testable import CatKit
@testable import MacShell

// Differential tests: MacShell's settings, catalog and theme (on the Rust core) against CatKit's,
// the reference until phase 3b records them as fixtures. Both modules declare the same names
// (`ModuleSettings`, `CatTheme`, `SleepModule`, …), so every shared name here is qualified with its
// module, and the key-code statics both declare on `UInt16` aren't used. CatKit is imported only in
// the differential test files (this one and StatsPlacementTests.swift).

@Suite struct SettingsBridgeTests {
    // MARK: - The catalog

    @Test func catalogMatchesCatKit() {
        let old = CatKit.BehaviorCatalog.standard.settingsOrder
        let new = MacShell.BehaviorCatalog.standard.settingsOrder
        #expect(new.count == 16)
        #expect(new.map(\.id.name) == old.map(\.id.name))
        for (n, o) in zip(new, old) {
            #expect(n.title == o.title)
            #expect(n.summary == o.summary)
            #expect(n.switchable == o.switchable)
            #expect(n.enabledByDefault == o.enabledByDefault, "\(o.id)")
            #expect(n.settings.count == o.settings.count, "\(o.id)")
            for (ns, os) in zip(n.settings, o.settings) {
                #expect(ns.module.name == os.module.name)
                #expect(ns.name == os.name)
                #expect(ns.storageKey == os.storageKey)
                #expect(ns.title == os.title)
                #expect(ns.footnote == os.footnote)
                #expect(Self.kind(ns.kind) == Self.kind(os.kind), "\(os.storageKey)")
                #expect(ns.defaultValue == Self.value(os.defaultValue), "\(os.storageKey)")
                #expect(ns.shownWhen == os.shownWhen)
                #expect(ns.shownWhenEquals?.name == os.shownWhenEquals?.name)
                #expect(ns.shownWhenEquals?.value == os.shownWhenEquals?.value)
            }
            #expect(n.previews.map(\.id) == o.previews.map(\.id), "\(o.id)")
            #expect(n.previews.map(\.title) == o.previews.map(\.title))
            #expect(n.previews.map(\.when) == o.previews.map(\.when))
        }
        // Every switchable module (the core cat has no switch and no options).
        #expect(Set(MacShell.BehaviorCatalog.standard.modules.map(\.id.name))
            == Set(CatKit.BehaviorCatalog.standard.modules.filter(\.switchable).map(\.id.name)))

        // The menu's status line, for every mode and one the tree doesn't know.
        let modes = CatKit.BehaviorCatalog.standard.modes
        for spec in modes.specs {
            #expect(MacShell.Mode(spec.id.name).statusText == modes.resolved(spec.id)[CatKit.StatusText.self].text)
        }
        #expect(MacShell.Mode("noSuchMode").statusText == modes.resolved(CatKit.Mode("noSuchMode"))[CatKit.StatusText.self].text)
        #expect(MacShell.Mode.asleep.statusText == "Napping")

        // The modules and typed keys the app names in code.
        #expect(MacShell.SleepModule().id.name == CatKit.SleepModule().id.name)
        #expect(MacShell.SleepModule().title == CatKit.SleepModule().title)
        #expect(MacShell.PettingModule().settings.map(\.storageKey) == CatKit.PettingModule().settings.map(\.storageKey))
        #expect(MacShell.BatteryModule().enabledByDefault == CatKit.BatteryModule().enabledByDefault)
        #expect(MacShell.MusicModule().summary == CatKit.MusicModule().summary)
        #expect(MacShell.PopcornModule().previews.map(\.id) == CatKit.PopcornModule().previews.map(\.id))
        Self.expectSame(MacShell.PettingModule.purr, CatKit.PettingModule.purr)
        Self.expectSame(MacShell.PettingModule.purrVolume, CatKit.PettingModule.purrVolume)
        Self.expectSame(MacShell.ChristmasModule.when, CatKit.ChristmasModule.when)
        Self.expectSame(MacShell.NewYearModule.when, CatKit.NewYearModule.when)
        Self.expectSame(MacShell.NewYearModule.lightMode, CatKit.NewYearModule.lightMode)
        Self.expectSame(MacShell.KeyboardBacklightModule.mode, CatKit.KeyboardBacklightModule.mode)
        Self.expectSame(MacShell.KeyboardBacklightModule.brightness, CatKit.KeyboardBacklightModule.brightness)
        Self.expectSame(MacShell.SleepModule.fallAsleepAfter, CatKit.SleepModule.fallAsleepAfter)
        #expect(MacShell.BrainConfig().sleepDelay == CatKit.BrainConfig().sleepDelay)
        #expect(MacShell.BehaviorCatalog.standard.sleepDelay == 120)
    }

    // MARK: - The store

    /// Review Focus 1, upgrading from 1.0.0: preferences CatKit wrote (every module key, the 10
    /// legacy keys, the theme) read back by MacShell exactly as CatKit reads them, and the legacy
    /// keys copied the same way.
    @Test func storedSettingsReadAsCatKitReadsThem() throws {
        try Self.withDefaults { catKit, shell in
            let written = try JSONEncoder().encode(
                CatKit.CatTheme(fur: .calico, eyes: .copper, accessory: .bowTie, keyboard: .midnight, increaseContrast: true))
            for d in [catKit, shell] { try Self.seed(d, theme: written) }
            CatKit.ModuleSettingsStore.migrateLegacyKeys(in: catKit)
            let old = CatKit.ModuleSettingsStore.load(from: catKit, modules: CatKit.BehaviorCatalog.standard.modules)
            let new = MacShell.ModuleSettingsStore.load(from: shell)
            #expect(Self.values(new) == Self.values(old))
            #expect(Self.values(new).count > 30)
            // The migration wrote what CatKit's wrote, of the same types.
            #expect(Self.stored(shell) == Self.stored(catKit))
            #expect(Self.stored(shell)["catav.sleep.fallAsleepAfter"] == "n:100.0")
            #expect(Self.stored(shell)["catav.reactions.on"] == "b:false")
            #expect(Self.stored(shell)["catav.petting.purrVolume"] == "n:1.0")
            // Read twice, the same.
            #expect(Self.values(MacShell.ModuleSettingsStore.load(from: shell)) == Self.values(old))

            let theme = try #require(shell.data(forKey: "catav.theme"))
            let read = try JSONDecoder().decode(MacShell.CatTheme.self, from: theme)
            let expected = try JSONDecoder().decode(CatKit.CatTheme.self, from: try #require(catKit.data(forKey: "catav.theme")))
            #expect(Self.same(read, expected))
            #expect(read.fur == .calico && read.accessory == .bowTie && read.increaseContrast)
        }
        // Nothing stored: everything at its default, nothing written.
        try Self.withDefaults { _, shell in
            #expect(MacShell.ModuleSettingsStore.load(from: shell) == MacShell.ModuleSettings())
            #expect(Self.stored(shell).isEmpty)
        }
    }

    @Test func saveWritesWhatCatKitWrites() throws {
        try Self.withDefaults { catKit, shell in
            let old = Self.everyKeyChanged()
            let new = Self.shell(old)
            #expect(Self.values(new) == Self.values(old))
            CatKit.ModuleSettingsStore.save(old, to: catKit, modules: CatKit.BehaviorCatalog.standard.modules)
            MacShell.ModuleSettingsStore.save(new, to: shell)
            #expect(Self.stored(shell) == Self.stored(catKit))
            #expect(Self.stored(shell).count == Self.values(old).count)
            #expect(Self.stored(shell)["catav.breakReminders.on"] == "b:true")
            #expect(Self.stored(shell)["catav.nightEyes.latitude"] == "n:48.9")
            // And they read back.
            #expect(MacShell.ModuleSettingsStore.load(from: shell) == new)
        }
        try Self.withDefaults { catKit, shell in
            CatKit.ModuleSettingsStore.save(CatKit.ModuleSettings(), to: catKit, modules: CatKit.BehaviorCatalog.standard.modules)
            MacShell.ModuleSettingsStore.save(MacShell.ModuleSettings(), to: shell)
            #expect(Self.stored(shell).isEmpty && Self.stored(catKit).isEmpty)
        }
    }

    // MARK: - The settings value

    @Test func showsIsOnAndClearLocationAgree() {
        let modules = zip(MacShell.BehaviorCatalog.standard.settingsOrder, CatKit.BehaviorCatalog.standard.settingsOrder)
        var compared = 0
        for (n, o) in modules {
            // Each toggle in both states and each choice at each of its values and one it doesn't list.
            var cases: [(CatKit.ModuleSettings, MacShell.ModuleSettings)] = [(CatKit.ModuleSettings(), MacShell.ModuleSettings())]
            for (ns, os) in zip(n.settings, o.settings) {
                var values: [CatKit.SettingValue] = []
                switch os.kind {
                case .toggle: values = [.bool(false), .bool(true)]
                case .choice(let choices): values = choices.map { .number($0.value) } + [.number(-7)]
                default: break
                }
                for v in values {
                    var a = CatKit.ModuleSettings(), c = MacShell.ModuleSettings()
                    a[spec: os] = v
                    c[spec: ns] = Self.value(v)
                    cases.append((a, c))
                }
            }
            for (a, c) in cases {
                for on in [nil, false, true] {
                    var a = a, c = c
                    if let on {
                        a.set(o.id, on: on)
                        c.set(n.id, on: on)
                    }
                    #expect(c.isOn(n) == a.isOn(o))
                    #expect(c.isOn(n.id, default: false) == a.isOn(o.id, default: false))
                    #expect(c == Self.shell(a))
                    for (ns, os) in zip(n.settings, o.settings) {
                        #expect(c.shows(ns, in: n.settings) == a.shows(os, in: o.settings), "\(os.storageKey)")
                        #expect(c[spec: ns] == Self.value(a[spec: os]))
                        compared += 1
                    }
                }
            }
            // A set place, forgotten: no longer set, its coordinates zeroed; anything else is a no-op.
            for (ns, os) in zip(n.settings, o.settings) {
                var a = CatKit.ModuleSettings()
                a[spec: os] = .bool(true)
                if case let .location(lat, lon) = os.kind {
                    a[lat] = 50.4
                    a[lon] = 30.5
                }
                var c = Self.shell(a)
                a.clearLocation(os)
                c.clearLocation(ns)
                #expect(Self.values(c) == Self.values(a), "\(os.storageKey)")
            }
        }
        #expect(compared > 400)
        // The typed keys read and write what CatKit's do.
        var a = CatKit.ModuleSettings(), c = MacShell.ModuleSettings()
        #expect(c[MacShell.PettingModule.purrVolume] == a[CatKit.PettingModule.purrVolume])
        #expect(c[MacShell.PettingModule.purr] == a[CatKit.PettingModule.purr])
        a[CatKit.PettingModule.purrVolume] = 0.8
        c[MacShell.PettingModule.purrVolume] = 0.8
        a[CatKit.PettingModule.purr] = true
        c[MacShell.PettingModule.purr] = true
        #expect(Self.values(c) == Self.values(a))
        #expect(c.isOn(MacShell.SleepModule()) == a.isOn(CatKit.SleepModule()))
        a.set(.sleep, on: false)
        c.set(.sleep, on: false)
        #expect(c.isOn(MacShell.SleepModule()) == a.isOn(CatKit.SleepModule()))
        var config = MacShell.BrainConfig()
        config.sleepDelay = 300
        #expect(config.modules[MacShell.SleepModule.fallAsleepAfter] == 300)
    }

    // MARK: - The theme

    @Test func themeJSONRoundTripsCatKits() throws {
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.sortedKeys]
        for old in Self.galleryThemes() {
            let data = try encoder.encode(old)
            let new = try JSONDecoder().decode(MacShell.CatTheme.self, from: data)
            #expect(Self.same(new, old))
            #expect(try encoder.encode(new) == data)
            #expect(try JSONDecoder().decode(CatKit.CatTheme.self, from: try encoder.encode(new)) == old)
            #expect(MacShell.CoreQuery.palette(new) != nil, "the core takes \(String(decoding: data, as: UTF8.self))")
        }
        #expect(Self.galleryThemes().count == 28)
        #expect(Self.same(MacShell.CatTheme.ink, CatKit.CatTheme.ink))

        // The options, in CatKit's order, with its names.
        #expect(MacShell.FurColor.allCases.map(\.rawValue) == CatKit.FurColor.allCases.map(\.rawValue))
        #expect(MacShell.FurColor.allCases.map(\.displayName) == CatKit.FurColor.allCases.map(\.displayName))
        #expect(MacShell.EyeColor.allCases.map(\.rawValue) == CatKit.EyeColor.allCases.map(\.rawValue))
        #expect(MacShell.EyeColor.allCases.map(\.displayName) == CatKit.EyeColor.allCases.map(\.displayName))
        #expect(MacShell.Accessory.allCases.map(\.rawValue) == CatKit.Accessory.allCases.map(\.rawValue))
        #expect(MacShell.Accessory.allCases.map(\.displayName) == CatKit.Accessory.allCases.map(\.displayName))
        #expect(MacShell.KeyboardFinish.allCases.map(\.rawValue) == CatKit.KeyboardFinish.allCases.map(\.rawValue))
        #expect(MacShell.KeyboardFinish.allCases.map(\.displayName) == CatKit.KeyboardFinish.allCases.map(\.displayName))
        #expect(MacShell.Accessory.bowTie.displayName == "Bow Tie")
    }

    @Test func palettesMatchCatKit() throws {
        for old in Self.galleryThemes() {
            let new = try Self.shell(old)
            let n = new.palette, o = old.palette
            #expect(Self.rgba(n.fur) == Self.rgba(o.fur))
            #expect(Self.rgba(n.patchA) == Self.rgba(o.patchA))
            #expect(Self.rgba(n.patchB) == Self.rgba(o.patchB))
            #expect(Self.rgba(n.iris) == Self.rgba(o.iris))
            #expect(Self.rgba(n.kbBody) == Self.rgba(o.kbBody))
            #expect(n.iris.cgColor.components == o.iris.cgColor.components)
        }
        // The swatches Settings shows.
        let copper = MacShell.CatTheme(eyes: .copper).palette.iris
        #expect(copper == MacShell.RGBA(r: 0xDB / 255.0, g: 0x8F / 255.0, b: 0x45 / 255.0, a: 1))
    }

    // MARK: - Bedtime and the senses

    @Test func bedtimeAndSensesAgree() {
        // Bedtime over a day (and past its ends), for Sleep and Bedtime on, off and unset and
        // From–To windows that don't wrap, wrap, are empty or fractional.
        let windows: [(Double, Double)?] = [nil, (540, 1020), (1380, 360), (600, 600), (90.7, 30.2), (0, 1440)]
        let minutes = Array(stride(from: -5, through: 1445, by: 11)) + [0, 359, 360, 1379, 1380, 1439, .min, .max]
        var mismatches: [String] = []
        var compared = 0
        for sleep in [nil, false, true] {
            for bedtime in [nil, false, true] {
                for window in windows {
                    var changes: [Change] = []
                    if let sleep { changes.append(.on("sleep", sleep)) }
                    if let bedtime { changes.append(.flag("sleep.bedtime", bedtime)) }
                    if let window {
                        changes += [.option("sleep.bedtimeStart", window.0), .option("sleep.bedtimeEnd", window.1)]
                    }
                    let (old, new) = Self.both(changes)
                    for m in minutes {
                        let a = CatKit.SleepModule.isBedtime(old, minuteOfDay: m)
                        let b = MacShell.SleepModule.isBedtime(new, minuteOfDay: m)
                        if a != b { mismatches.append("\(changes) at \(m): \(a) vs \(b)") }
                        compared += 1
                    }
                }
            }
        }
        #expect(mismatches.isEmpty, "\(mismatches.prefix(5))")
        #expect(compared > 7000)

        // What the senses read, for every combination of the switches and modes they look at.
        for backlight in [nil, false, true] {
            for mode in [nil, 0.0, 1.0, 2.0] {
                for popcorn in [nil, false, true] {
                    for music in [nil, false, true] {
                        for battery in [nil, false, true] {
                            var changes: [Change] = []
                            if let backlight { changes.append(.on("keyboardBacklight", backlight)) }
                            if let mode { changes.append(.option("keyboardBacklight.mode", mode)) }
                            if let popcorn { changes.append(.on("popcorn", popcorn)) }
                            if let music { changes.append(.on("music", music)) }
                            if let battery { changes.append(.on("battery", battery)) }
                            let (old, new) = Self.both(changes)
                            #expect(MacShell.KeyboardBacklightModule.wantsReadings(new) == CatKit.KeyboardBacklightModule.wantsReadings(old))
                            #expect(MacShell.VideoSense.wanted(new) == CatKit.VideoSense.wanted(old))
                            #expect(new.isOn(MacShell.BatteryModule()) == old.isOn(CatKit.BatteryModule()))
                            #expect(new.isOn(MacShell.MusicModule()) == old.isOn(CatKit.MusicModule()))
                            let wanted = MacShell.CoreQuery.sensesWanted(new)
                            #expect(wanted?.battery == old.isOn(CatKit.BatteryModule()))
                            #expect(wanted?.music == old.isOn(CatKit.MusicModule()))
                        }
                    }
                }
            }
        }

        // When a backlight reading is sent.
        let olds: [Double??] = [.none, .some(nil), .some(0), .some(0.5), .some(1)]
        let news: [Double?] = [nil, 0, 0.5, 0.505, 0.52, 1]
        for old in olds {
            for new in news {
                #expect(MacShell.KeyboardBacklightModule.shouldReport(old: old, new: new)
                    == CatKit.KeyboardBacklightModule.shouldReport(old: old, new: new), "\(String(describing: old)) \(String(describing: new))")
            }
        }

        // Which kinds of apps play sound.
        let lists: [[(bundleID: String, output: Bool, input: Bool)]] = [
            [],
            [("com.spotify.client", true, false)],
            [("com.spotify.client", false, false), ("com.apple.WebKit.GPU.0", true, false)],
            [("com.google.Chrome.helper", true, true), ("us.zoom.xos", false, true)],
            [("app.catav.Catav", true, true), ("com.apple.Music", true, false), ("org.example", true, true)],
        ]
        for processes in lists {
            for own in ["", "app.catav.Catav", "com.spotify.client"] {
                let a = CatKit.AudioActivity.classify(processes, own: own)
                let b = MacShell.AudioActivity.classify(processes, own: own)
                #expect(b.musicApp == a.musicApp && b.browser == a.browser && b.microphone == a.microphone, "\(processes) \(own)")
            }
        }
    }

    // MARK: - Helpers

    /// One setting for both sides: a switch by module id, a number or flag by storage key.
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

    static func both(_ changes: [Change]) -> (CatKit.ModuleSettings, MacShell.ModuleSettings) {
        var old = CatKit.ModuleSettings(), new = MacShell.ModuleSettings()
        for change in changes {
            switch change {
            case let .on(id, on):
                old.set(CatKit.ModuleID(id), on: on)
                new.set(MacShell.ModuleID(id), on: on)
            case let .option(key, n):
                let (m, name) = split(key)
                old[CatKit.SettingKey<Double>(CatKit.ModuleID(m), name, default: 0)] = n
                new[MacShell.SettingKey<Double>(MacShell.ModuleID(m), name, default: 0)] = n
            case let .flag(key, b):
                let (m, name) = split(key)
                old[CatKit.SettingKey<Bool>(CatKit.ModuleID(m), name, default: false)] = b
                new[MacShell.SettingKey<Bool>(MacShell.ModuleID(m), name, default: false)] = b
            }
        }
        return (old, new)
    }

    static func split(_ key: String) -> (String, String) {
        let parts = key.split(separator: ".", maxSplits: 1).map(String.init)
        return (parts[0], parts[1])
    }

    /// CatKit's settings, set the same way through MacShell's API.
    static func shell(_ old: CatKit.ModuleSettings) -> MacShell.ModuleSettings {
        both(old.entries.map { e in
            switch e.value {
            case .bool(let b): e.key.contains(".") ? .flag(e.key, b) : .on(e.key, b)
            case .number(let n): .option(e.key, n)
            }
        }).1
    }

    static func value(_ v: CatKit.SettingValue) -> MacShell.SettingValue {
        switch v {
        case .bool(let b): .bool(b)
        case .number(let n): .number(n)
        }
    }

    static func values(_ s: CatKit.ModuleSettings) -> [String: MacShell.SettingValue] {
        Dictionary(uniqueKeysWithValues: s.entries.map { ($0.key, value($0.value)) })
    }

    static func values(_ s: MacShell.ModuleSettings) -> [String: MacShell.SettingValue] {
        Dictionary(uniqueKeysWithValues: s.entries.map { ($0.key, $0.value) })
    }

    static func kind(_ k: CatKit.SettingKind) -> String {
        switch k {
        case .toggle: "toggle"
        case .choice(let c): "choice " + c.map { "\($0.label)=\($0.value)" }.joined(separator: ", ")
        case .slider(let r): "slider \(r.lowerBound)...\(r.upperBound)"
        case .timeOfDay: "timeOfDay"
        case let .location(lat, lon): "location \(lat.storageKey) \(lat.defaultValue) \(lon.storageKey) \(lon.defaultValue)"
        }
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

    static func expectSame<V: Sendable & Equatable>(_ n: MacShell.SettingKey<V>, _ o: CatKit.SettingKey<V>,
                                                    sourceLocation: SourceLocation = #_sourceLocation) {
        #expect(n.module.name == o.module.name, sourceLocation: sourceLocation)
        #expect(n.name == o.name, sourceLocation: sourceLocation)
        #expect(n.storageKey == o.storageKey, sourceLocation: sourceLocation)
        #expect(n.defaultValue == o.defaultValue, sourceLocation: sourceLocation)
    }

    /// Every switch and option set away from its default (a place set, with its coordinates).
    static func everyKeyChanged(except skipped: Set<String> = []) -> CatKit.ModuleSettings {
        var s = CatKit.ModuleSettings()
        for (i, m) in CatKit.BehaviorCatalog.standard.settingsOrder.enumerated() {
            if !skipped.contains("catav.\(m.id.name).on") { s.set(m.id, on: !m.enabledByDefault) }
            for spec in m.settings where !skipped.contains("catav.\(spec.storageKey)") {
                switch spec.defaultValue {
                case .bool(let b): s[spec: spec] = .bool(!b)
                case .number(let n): s[spec: spec] = .number(n + 1.5 + Double(i))
                }
                if case let .location(lat, lon) = spec.kind {
                    s[lat] = 48.9
                    s[lon] = -2.3
                }
            }
        }
        return s
    }

    /// What 1.0.0 may have left: CatKit's save of every module key but the new homes of half the
    /// legacy keys, then all 10 legacy keys (one switch stored as a number and one number as a
    /// switch, as `defaults write` can), then a theme by CatKit's encoder (`theme`: encoded once,
    /// since `JSONEncoder` doesn't fix its key order and `stored` compares the bytes).
    static func seed(_ d: UserDefaults, theme: Data) throws {
        let legacy = CatKit.ModuleSettingsStore.legacyKeys
        #expect(legacy.count == 10)
        let moved = Set(legacy.enumerated().filter { $0.offset.isMultiple(of: 2) }.map(\.element.new))
        CatKit.ModuleSettingsStore.save(everyKeyChanged(except: moved), to: d, modules: CatKit.BehaviorCatalog.standard.modules)
        for (i, k) in legacy.enumerated() {
            switch (k.isBool, i) {
            case (true, 4): d.set(0, forKey: k.old)
            case (true, _): d.set(i % 3 == 0, forKey: k.old)
            case (false, 8): d.set(true, forKey: k.old)
            case (false, _): d.set(Double(100 + 37 * i), forKey: k.old)
            }
        }
        d.set(theme, forKey: "catav.theme")
    }

    /// Two throwaway preferences domains, removed after.
    static func withDefaults(_ body: (UserDefaults, UserDefaults) throws -> Void) throws {
        let names = ["catav.tests.\(UUID().uuidString)", "catav.tests.\(UUID().uuidString)"]
        let a = try #require(UserDefaults(suiteName: names[0])), b = try #require(UserDefaults(suiteName: names[1]))
        defer { for n in names { UserDefaults.standard.removePersistentDomain(forName: n) } }
        try body(a, b)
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

    /// catsnap's 14 gallery looks (`Scenarios.galleryThemes`), each also with Increase Contrast.
    static func galleryThemes() -> [CatKit.CatTheme] {
        var out: [CatKit.CatTheme] = []
        for fur in CatKit.FurColor.allCases { out.append(CatKit.CatTheme(fur: fur)) }
        for acc in CatKit.Accessory.allCases where acc != .none { out.append(CatKit.CatTheme(accessory: acc)) }
        for eyes in CatKit.EyeColor.allCases where eyes != .gold { out.append(CatKit.CatTheme(eyes: eyes)) }
        for kb in CatKit.KeyboardFinish.allCases where kb != .spaceGray { out.append(CatKit.CatTheme(fur: .ginger, keyboard: kb)) }
        return out + out.map { var t = $0; t.increaseContrast = true; return t }
    }

    static func shell(_ theme: CatKit.CatTheme) throws -> MacShell.CatTheme {
        try JSONDecoder().decode(MacShell.CatTheme.self, from: JSONEncoder().encode(theme))
    }

    static func same(_ n: MacShell.CatTheme, _ o: CatKit.CatTheme) -> Bool {
        n.fur.rawValue == o.fur.rawValue && n.eyes.rawValue == o.eyes.rawValue && n.accessory.rawValue == o.accessory.rawValue
            && n.keyboard.rawValue == o.keyboard.rawValue && n.increaseContrast == o.increaseContrast
    }

    static func rgba(_ c: MacShell.RGBA) -> [Double] { [c.r, c.g, c.b, c.a].map(Double.init) }
    static func rgba(_ c: CatKit.RGBA) -> [Double] { [c.r, c.g, c.b, c.a].map(Double.init) }
}
