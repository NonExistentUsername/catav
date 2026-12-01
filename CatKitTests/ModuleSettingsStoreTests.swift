import Foundation
import Testing
@testable import CatKit

@Suite struct ModuleSettingsStoreTests {
    /// A throwaway preferences domain per test.
    private func withDefaults(_ body: (UserDefaults) -> Void) {
        let suite = "catav.tests.\(UUID().uuidString)"
        let defaults = UserDefaults(suiteName: suite)!
        body(defaults)
        defaults.removePersistentDomain(forName: suite)
    }

    private let modules = BehaviorCatalog.standardModules

    @Test func optionsKnowTheirModuleAndKey() {
        let spec = SleepModule().settings[0]
        #expect(spec.module == .sleep)
        #expect(spec.storageKey == "sleep.fallAsleepAfter")
    }

    @Test func untypedAccessMatchesTyped() {
        let spec = SleepModule().settings[0]
        var s = ModuleSettings()
        #expect(s[spec: spec] == .number(120))
        s[spec: spec] = .number(300)
        #expect(s[SleepModule.fallAsleepAfter] == 300)
    }

    @Test func legacyValuesCarryOver() {   // Review Focus 1
        withDefaults { d in
            d.set(300.0, forKey: "catav.sleepDelay")
            d.set(false, forKey: "catav.bedtimeEnabled")
            d.set(1320, forKey: "catav.bedtimeStart")
            d.set(420, forKey: "catav.bedtimeEnd")
            d.set(false, forKey: "catav.reactionsEnabled")
            d.set(true, forKey: "catav.breakRemindersEnabled")
            d.set(1500.0, forKey: "catav.breakInterval")
            d.set(true, forKey: "catav.purrEnabled")
            d.set(0.8, forKey: "catav.purrVolume")
            d.set(false, forKey: "catav.popcornWhileWatching")
            ModuleSettingsStore.migrateLegacyKeys(in: d)
            let s = ModuleSettingsStore.load(from: d, modules: modules)
            var c = BrainConfig()
            c.modules = s
            #expect(c.sleepDelay == 300)
            #expect(!c.reactionsEnabled)
            #expect(c.breakReminder == 1500)
            #expect(s[PettingModule.purr])
            #expect(s[PettingModule.purrVolume] == 0.8)
            #expect(!s[SleepModule.bedtime])
            #expect(s[SleepModule.bedtimeStart] == 1320)
            #expect(s[SleepModule.bedtimeEnd] == 420)
            #expect(!s.isOn(PopcornModule()))
        }
    }

    @Test func migrationNeverOverwritesAndKeepsOldKeys() {   // Review Focus 1
        withDefaults { d in
            d.set(60.0, forKey: "catav.sleep.fallAsleepAfter")
            d.set(300.0, forKey: "catav.sleepDelay")
            ModuleSettingsStore.migrateLegacyKeys(in: d)
            #expect(d.double(forKey: "catav.sleep.fallAsleepAfter") == 60)
            #expect(d.object(forKey: "catav.sleepDelay") != nil)
        }
    }

    @Test func saveThenLoadRoundTrips() {   // Review Focus 2 and 4
        withDefaults { d in
            var s = ModuleSettings()
            s[SleepModule.fallAsleepAfter] = 45          // not a declared choice
            s[PettingModule.purr] = false
            s[PettingModule.purrVolume] = 0.3             // kept while hidden
            s.set(.breakReminders, on: true)
            s[BreakRemindersModule.every] = 1500
            ModuleSettingsStore.save(s, to: d, modules: modules)
            #expect(ModuleSettingsStore.load(from: d, modules: modules) == s)
            #expect(d.object(forKey: "catav.sleep.bedtime") == nil)   // untouched options aren't stored
        }
    }

    @Test func bedtimeFollowsSleepOptions() {   // Review Focus 3
        var s = ModuleSettings()
        #expect(SleepModule.isBedtime(s, minuteOfDay: 1410))
        #expect(SleepModule.isBedtime(s, minuteOfDay: 120))
        #expect(!SleepModule.isBedtime(s, minuteOfDay: 720))
        s[SleepModule.bedtime] = false
        #expect(!SleepModule.isBedtime(s, minuteOfDay: 1410))
        s[SleepModule.bedtime] = true
        s.set(.sleep, on: false)
        #expect(!SleepModule.isBedtime(s, minuteOfDay: 1410))
        s.set(.sleep, on: true)
        s[SleepModule.bedtimeStart] = 600
        s[SleepModule.bedtimeEnd] = 900
        #expect(SleepModule.isBedtime(s, minuteOfDay: 700))
        #expect(!SleepModule.isBedtime(s, minuteOfDay: 1000))
    }
}
