import Foundation
import Testing
@testable import CatKit

// SettingsBridgeTests' fixtures: CatKit's answers to its questions (`ShellFixtureRecorder`), and
// the preferences 1.0.0 wrote.

extension ShellFixtureRecorder {
    @Test func settingsBridgeTests() throws {
        typealias T = SettingsBridgeTests
        try FixtureRecorder.write(Self.catalog(), "SettingsBridgeTests.catalogMatchesCatKit")

        // Upgrading from 1.0.0: the preferences it left (`seed`), then CatKit's migration and load.
        try SettingsBridgeTests.withDefaults { catKit in
            let written = try JSONEncoder().encode(
                CatKit.CatTheme(fur: .calico, eyes: .copper, accessory: .bowTie, keyboard: .midnight, increaseContrast: true))
            try Self.seed(catKit, theme: written)
            let domain = catKit.dictionaryRepresentation().filter { $0.key.hasPrefix("catav.") }
            let file = "SettingsBridgeTests.storedSettingsReadAsCatKitReadsThem.plist"
            try FixtureRecorder.write(PropertyListSerialization.data(fromPropertyList: domain, format: .xml, options: 0), to: file)
            // The file sets up the same preferences, of the same types.
            try SettingsBridgeTests.withDefaults { copy in
                for (key, value) in try T.preferences(file) { copy.set(value, forKey: key) }
                #expect(T.stored(copy) == T.stored(catKit))
                #expect(T.stored(copy).count == domain.count)
            }

            CatKit.ModuleSettingsStore.migrateLegacyKeys(in: catKit)
            let old = CatKit.ModuleSettingsStore.load(from: catKit, modules: CatKit.BehaviorCatalog.standard.modules)
            let theme = try JSONDecoder().decode(CatKit.CatTheme.self, from: try #require(catKit.data(forKey: "catav.theme")))
            try FixtureRecorder.write(T.Stored(legacyKeys: CatKit.ModuleSettingsStore.legacyKeys.map { .init(old: $0.old, new: $0.new, isBool: $0.isBool) },
                               values: Self.values(old), stored: T.stored(catKit), theme: T.Theme(theme)),
                      "SettingsBridgeTests.storedSettingsReadAsCatKitReadsThem")
        }

        // Every key saved, and the defaults saved.
        var saved = T.Saved(settings: [:], stored: [:], storedDefaults: [:])
        try SettingsBridgeTests.withDefaults { catKit in
            let old = Self.everyKeyChanged()
            CatKit.ModuleSettingsStore.save(old, to: catKit, modules: CatKit.BehaviorCatalog.standard.modules)
            (saved.settings, saved.stored) = (Self.values(old), T.stored(catKit))
        }
        try SettingsBridgeTests.withDefaults { catKit in
            CatKit.ModuleSettingsStore.save(CatKit.ModuleSettings(), to: catKit, modules: CatKit.BehaviorCatalog.standard.modules)
            saved.storedDefaults = T.stored(catKit)
        }
        try FixtureRecorder.write(saved, "SettingsBridgeTests.saveWritesWhatCatKitWrites")

        try FixtureRecorder.write(Self.shows(), "SettingsBridgeTests.showsIsOnAndClearLocationAgree")

        // The theme's JSON (which CatKit reads back as the same look), its options, its palettes.
        let sorted = JSONEncoder()
        sorted.outputFormatting = [.sortedKeys]
        let gallery = Self.galleryThemes()
        #expect(gallery.count == 28)
        var looks: [T.Themes.Look] = []
        var palettes: [T.Palettes.Entry] = []
        for theme in gallery {
            let json = String(decoding: try sorted.encode(theme), as: UTF8.self)
            #expect(try JSONDecoder().decode(CatKit.CatTheme.self, from: Data(json.utf8)) == theme)
            looks.append(.init(theme: T.Theme(theme), json: json))
            palettes.append(.init(theme: json, palette: T.Palette(theme.palette)))
        }
        func options<E: RawRepresentable>(_ cases: [E], _ name: (E) -> String) -> [T.Themes.Option] where E.RawValue == String {
            cases.map { .init(raw: $0.rawValue, name: name($0)) }
        }
        try FixtureRecorder.write(T.Themes(gallery: looks, ink: T.Theme(CatKit.CatTheme.ink),
                           fur: options(CatKit.FurColor.allCases, \.displayName), eyes: options(CatKit.EyeColor.allCases, \.displayName),
                           accessory: options(CatKit.Accessory.allCases, \.displayName),
                           keyboard: options(CatKit.KeyboardFinish.allCases, \.displayName)),
                  "SettingsBridgeTests.themeJSONRoundTripsCatKits")
        try FixtureRecorder.write(T.Palettes(palettes: palettes), "SettingsBridgeTests.palettesMatchCatKit")

        try FixtureRecorder.write(Self.bedtimeAndSenses(), "SettingsBridgeTests.bedtimeAndSensesAgree")
    }

    // MARK: - CatKit's answers

    static func catalog() -> SettingsBridgeTests.Catalog {
        let standard = CatKit.BehaviorCatalog.standard
        let modes = standard.modes
        let texts = modes.specs.map { (mode: $0.id.name, text: modes.resolved($0.id)[CatKit.StatusText.self].text) }
            + [(mode: "noSuchMode", text: modes.resolved(CatKit.Mode("noSuchMode"))[CatKit.StatusText.self].text)]
        return .init(
            modules: standard.settingsOrder.map { .init($0) },
            switchable: standard.modules.filter(\.switchable).map(\.id.name).sorted(),
            statusTexts: texts.map { .init(mode: $0.mode, text: $0.text) },
            sleepID: CatKit.SleepModule().id.name, sleepTitle: CatKit.SleepModule().title,
            pettingStorageKeys: CatKit.PettingModule().settings.map(\.storageKey),
            batteryEnabledByDefault: CatKit.BatteryModule().enabledByDefault,
            musicSummary: CatKit.MusicModule().summary,
            popcornPreviewIDs: CatKit.PopcornModule().previews.map(\.id),
            typedKeys: [
                "PettingModule.purr": .init(CatKit.PettingModule.purr),
                "PettingModule.purrVolume": .init(CatKit.PettingModule.purrVolume),
                "ChristmasModule.when": .init(CatKit.ChristmasModule.when),
                "NewYearModule.when": .init(CatKit.NewYearModule.when),
                "NewYearModule.lightMode": .init(CatKit.NewYearModule.lightMode),
                "KeyboardBacklightModule.mode": .init(CatKit.KeyboardBacklightModule.mode),
                "KeyboardBacklightModule.brightness": .init(CatKit.KeyboardBacklightModule.brightness),
                "SleepModule.fallAsleepAfter": .init(CatKit.SleepModule.fallAsleepAfter),
            ],
            sleepDelay: CatKit.BrainConfig().sleepDelay)
    }

    static func shows() -> SettingsBridgeTests.Shows {
        var cases: [SettingsBridgeTests.Shows.Case] = []
        var clears: [SettingsBridgeTests.Shows.Clear] = []
        for o in CatKit.BehaviorCatalog.standard.settingsOrder {
            var sets: [(CatKit.SettingSpec, CatKit.SettingValue)?] = [nil]
            for os in o.settings {
                switch os.kind {
                case .toggle: sets += [(os, .bool(false)), (os, .bool(true))]
                case .choice(let choices): sets += choices.map { (os, .number($0.value)) } + [(os, .number(-7))]
                default: break
                }
            }
            for set in sets {
                for on in [nil, false, true] as [Bool?] {
                    var a = CatKit.ModuleSettings()
                    if let (spec, value) = set { a[spec: spec] = value }
                    if let on { a.set(o.id, on: on) }
                    cases.append(.init(module: o.id.name, set: set.map { "\($0.0.storageKey)=\(typed($0.1))" }, on: on,
                                       isOn: a.isOn(o), isOnByDefaultOff: a.isOn(o.id, default: false), values: values(a),
                                       shows: o.settings.map { a.shows($0, in: o.settings) },
                                       options: o.settings.map { typed(a[spec: $0]) }))
                }
            }
            for os in o.settings {
                var a = CatKit.ModuleSettings()
                a[spec: os] = .bool(true)
                if case let .location(lat, lon) = os.kind {
                    a[lat] = 50.4
                    a[lon] = 30.5
                }
                let before = values(a)
                a.clearLocation(os)
                clears.append(.init(storageKey: os.storageKey, before: before, after: values(a)))
            }
        }
        var a = CatKit.ModuleSettings()
        let (purrVolume, purr) = (a[CatKit.PettingModule.purrVolume], a[CatKit.PettingModule.purr])
        a[CatKit.PettingModule.purrVolume] = 0.8
        a[CatKit.PettingModule.purr] = true
        let set = values(a), sleepOn = a.isOn(CatKit.SleepModule())
        a.set(.sleep, on: false)
        return .init(cases: cases, clears: clears,
                     typedKeys: .init(purrVolume: purrVolume, purr: purr, values: set, sleepOn: sleepOn,
                                      sleepOnAfterSwitchingOff: a.isOn(CatKit.SleepModule())))
    }

    static func bedtimeAndSenses() -> SettingsBridgeTests.BedtimeAndSenses {
        typealias T = SettingsBridgeTests
        let bedtime = T.bedtimeConfigs().map { changes in
            let old = settings(changes)
            return T.BedtimeAndSenses.Bedtime(changes: T.describe(changes),
                                              answers: T.minutes.map { CatKit.SleepModule.isBedtime(old, minuteOfDay: $0) ? "1" : "0" }.joined())
        }
        let senses = T.senseConfigs().map { changes in
            let old = settings(changes)
            return T.BedtimeAndSenses.Senses(changes: T.describe(changes),
                                             backlightWantsReadings: CatKit.KeyboardBacklightModule.wantsReadings(old),
                                             videoWanted: CatKit.VideoSense.wanted(old), batteryOn: old.isOn(CatKit.BatteryModule()),
                                             musicOn: old.isOn(CatKit.MusicModule()))
        }
        let reports = T.reportCases().map { before, after in
            T.BedtimeAndSenses.Report(old: String(describing: before), new: String(describing: after),
                                      report: CatKit.KeyboardBacklightModule.shouldReport(old: before, new: after))
        }
        let audio = T.audioCases().map { processes, own in
            let a = CatKit.AudioActivity.classify(processes, own: own)
            return T.BedtimeAndSenses.Audio(processes: "\(processes)", own: own, musicApp: a.musicApp, browser: a.browser,
                                            microphone: a.microphone)
        }
        return .init(minutes: T.minutes, bedtime: bedtime, senses: senses, shouldReport: reports, audio: audio)
    }

    // MARK: - CatKit's settings

    static func settings(_ changes: [SettingsBridgeTests.Change]) -> CatKit.ModuleSettings {
        var s = CatKit.ModuleSettings()
        for change in changes {
            switch change {
            case let .on(id, on):
                s.set(CatKit.ModuleID(id), on: on)
            case let .option(key, n):
                let (m, name) = SettingsBridgeTests.split(key)
                s[CatKit.SettingKey<Double>(CatKit.ModuleID(m), name, default: 0)] = n
            case let .flag(key, b):
                let (m, name) = SettingsBridgeTests.split(key)
                s[CatKit.SettingKey<Bool>(CatKit.ModuleID(m), name, default: false)] = b
            }
        }
        return s
    }

    static func typed(_ v: CatKit.SettingValue) -> String {
        switch v {
        case .bool(let b): "b:\(b)"
        case .number(let n): "n:\(n)"
        }
    }

    static func values(_ s: CatKit.ModuleSettings) -> [String: String] {
        Dictionary(uniqueKeysWithValues: s.entries.map { ($0.key, typed($0.value)) })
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
    /// switch, as `defaults write` can), then a theme by CatKit's encoder.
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

    /// catsnap's 14 gallery looks (`Scenarios.galleryThemes`), each also with Increase Contrast.
    static func galleryThemes() -> [CatKit.CatTheme] {
        var out: [CatKit.CatTheme] = []
        for fur in CatKit.FurColor.allCases { out.append(CatKit.CatTheme(fur: fur)) }
        for acc in CatKit.Accessory.allCases where acc != .none { out.append(CatKit.CatTheme(accessory: acc)) }
        for eyes in CatKit.EyeColor.allCases where eyes != .gold { out.append(CatKit.CatTheme(eyes: eyes)) }
        for kb in CatKit.KeyboardFinish.allCases where kb != .spaceGray { out.append(CatKit.CatTheme(fur: .ginger, keyboard: kb)) }
        return out + out.map { var t = $0; t.increaseContrast = true; return t }
    }
}

extension SettingsBridgeTests.Catalog.Module {
    init(_ m: any CatKit.BehaviorModule) {
        self.init(id: m.id.name, title: m.title, summary: m.summary, switchable: m.switchable, enabledByDefault: m.enabledByDefault,
                  settings: m.settings.map { .init($0) },
                  previews: m.previews.map { .init(id: $0.id, title: $0.title, when: $0.when) })
    }
}

extension SettingsBridgeTests.Catalog.Spec {
    init(_ s: CatKit.SettingSpec) {
        self.init(module: s.module.name, name: s.name, storageKey: s.storageKey, title: s.title, footnote: s.footnote,
                  kind: ShellFixtureRecorder.kind(s.kind), defaultValue: ShellFixtureRecorder.typed(s.defaultValue),
                  shownWhen: s.shownWhen, shownWhenEquals: s.shownWhenEquals.map { .init(name: $0.name, value: $0.value) })
    }
}

extension SettingsBridgeTests.Catalog.Key {
    init(_ k: CatKit.SettingKey<Bool>) {
        self.init(module: k.module.name, name: k.name, storageKey: k.storageKey, defaultValue: "b:\(k.defaultValue)")
    }

    init(_ k: CatKit.SettingKey<Double>) {
        self.init(module: k.module.name, name: k.name, storageKey: k.storageKey, defaultValue: "n:\(k.defaultValue)")
    }
}

extension SettingsBridgeTests.Theme {
    init(_ t: CatKit.CatTheme) {
        (fur, eyes, accessory, keyboard) = (t.fur.rawValue, t.eyes.rawValue, t.accessory.rawValue, t.keyboard.rawValue)
        increaseContrast = t.increaseContrast
    }
}

extension SettingsBridgeTests.Palette {
    init(_ p: CatKit.CatPalette) {
        func rgba(_ c: CatKit.RGBA) -> [Double] { [c.r, c.g, c.b, c.a].map(Double.init) }
        (fur, patchA, patchB, iris, kbBody) = (rgba(p.fur), rgba(p.patchA), rgba(p.patchB), rgba(p.iris), rgba(p.kbBody))
        irisComponents = p.iris.cgColor.components?.map(Double.init)
    }
}
