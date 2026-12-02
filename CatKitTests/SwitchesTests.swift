import CoreGraphics
import Foundation
import Testing
@testable import CatKit

/// Module switches and options, enforced by the system: an off module's moods don't start (a cat in
/// one leaves), its activities aren't picked, its rules are silent and its props slide away; what's
/// already in progress finishes. Options are typed reads with defaults; the old config fields map onto them.
@Suite struct SwitchesTests {
    private func frame(_ cat: TestCat, at t: TimeInterval) -> TestCat.Frame { cat.frames.min { abs($0.t - t) < abs($1.t - t) }! }
    private func bucket(_ f: TestCat.Frame) -> PropState? { f.output.props.first { $0.id == .popcornBucket } }
    private func modes(_ cat: TestCat) -> Set<Mode> { Set(cat.frames.map(\.output.mode)) }

    /// `config` with the module switched off.
    private func off(_ id: ModuleID, _ config: BrainConfig = BrainConfig()) -> BrainConfig {
        var c = config
        c.modules.set(id, on: false)
        return c
    }

    /// The modes a cat with `config` goes through until `end`, given what happens.
    private func modes(_ config: BrainConfig, until end: TimeInterval, _ script: (TestCat) -> Void = { _ in }) -> Set<Mode> {
        let cat = TestCat(config: config, fps: 10)
        script(cat)
        cat.run(until: end)
        return modes(cat)
    }

    @Test func eachModuleOffStopsItsMoods() {
        let sleepy = GoldenScenarios.config { $0.sleepDelay = 6 }
        #expect(modes(sleepy, until: 20).contains(.asleep))
        #expect(!modes(off(.sleep, sleepy), until: 20).contains(.asleep))
        #expect(!modes(off(.sleep, sleepy), until: 20).contains(.drowsy))

        let video: (TestCat) -> Void = { $0.send(VideoPlayingChanged(on: true), at: 0) }
        #expect(modes(BrainConfig(), until: 10, video).contains(.watchingVideo))
        let noPopcorn = TestCat(config: off(.popcorn), fps: 10)
        video(noPopcorn)
        noPopcorn.run(until: 40)
        #expect(!modes(noPopcorn).contains(.watchingVideo))
        #expect(noPopcorn.frames.allSatisfy { $0.output.props.isEmpty })

        let strokes: (TestCat) -> Void = { $0.stroke(from: 1, to: 5) }
        #expect(modes(BrainConfig(), until: 8, strokes).contains(.petting))
        #expect(!modes(off(.petting), until: 8, strokes).contains(.petting))

        // Ruling R3: break reminders configured on (every 3 s), then switched off before typing starts.
        let breaks = GoldenScenarios.config { $0.breakReminder = 3 }
        let typing: (TestCat) -> Void = { $0.type(String(repeating: "a", count: 12), from: 0.5, every: 0.5) }
        #expect(modes(breaks, until: 40, typing).contains(.breakNudge))
        #expect(!modes(off(.breakReminders, breaks), until: 40, typing).contains(.breakNudge))
    }

    @Test func sleepOffWhileAsleepWakesCleanly() {   // Review Focus 1
        let sleepy = GoldenScenarios.config { $0.sleepDelay = 6 }
        let cat = TestCat(config: sleepy)
        cat.set(off(.sleep, sleepy), at: 8)
        cat.run(until: 9)
        #expect(frame(cat, at: 7).output.mode == .asleep)
        #expect(frame(cat, at: 7.9).pose.zzz)
        #expect(frame(cat, at: 8.1).output.mode != .asleep)
        #expect(!frame(cat, at: 9).pose.zzz)
    }

    @Test func idleLifeOffNeverPicksAnything() {   // Review Focus 2
        let cat = TestCat(config: off(.idleLife, GoldenScenarios.config { $0.sleepDelay = 900 }), fps: 5)
        cat.pointer(CGPoint(x: 40, y: 150), at: 1)
        cat.run(until: 400)
        #expect(modes(cat).contains(.drowsy))
        // None of Idle life's own (a routine, from its own module, may still come after 90 s away).
        #expect(cat.startedActivities.allSatisfy { BehaviorCatalog.standard.owner(of: $0) != .idleLife })
        // A resting cat sits still: eyes ahead rather than on the pointer.
        #expect(cat.frames.allSatisfy { $0.output.gaze == .none })
    }

    @Test func offRulesAreSilent() {
        func gestures(_ config: BrainConfig) -> [Gesture] {
            let cat = TestCat(config: config)
            for i in 0..<6 { cat.press(.delete, at: 0.5 + Double(i) * 0.2) }
            cat.press(.return, at: 2)
            cat.run(until: 4)
            return cat.gestures
        }
        let on = gestures(BrainConfig()), silent = gestures(off(.reactions))
        #expect(on.contains(.enterTap) && on.contains(.earsFlat))
        #expect(!silent.contains(.enterTap))
        #expect(!silent.contains(.earsFlat))
    }

    @Test func offPropsSlideAwayAndResume() {
        let cat = TestCat(fps: 10)
        cat.send(VideoPlayingChanged(on: true), at: 0)
        cat.set(off(.popcorn), at: 10)
        cat.set(BrainConfig(), at: 15)
        cat.run(until: 16)
        let before = bucket(frame(cat, at: 9.9))
        #expect(before != nil)
        #expect(cat.frames.filter { $0.t >= 10.1 && $0.t < 15 }.allSatisfy { $0.output.props.isEmpty })
        #expect(frame(cat, at: 12).output.mode != .watchingVideo)
        #expect(bucket(frame(cat, at: 15.1)) == before)
        #expect(frame(cat, at: 15.1).output.mode == .watchingVideo)
    }

    @Test func inProgressThingsFinish() {
        func pose(groom: Bool) -> Pose {
            let cat = TestCat()
            if groom { cat.play(.groom, at: 1) }
            cat.set(off(.idleLife), at: 1.5)
            cat.run(until: 3)
            return cat.pose
        }
        #expect(pose(groom: true) != pose(groom: false))
    }

    @Test func optionsAcceptValuesOutsideTheirChoices() {   // Review Focus 5
        var config = BrainConfig()
        config.sleepDelay = 12
        #expect(config.modules[SleepModule.fallAsleepAfter] == 12)
        #expect(config.sleepDelay == 12)
        let spec = SleepModule().settings.first { $0.name == SleepModule.fallAsleepAfter.name }
        guard case .choice(let choices)? = spec?.kind else { Issue.record("Fall asleep after is a choice"); return }
        #expect(!choices.contains { $0.value == 12 })
    }

    @Test func oldConfigFieldsMapOntoOptions() {
        var config = BrainConfig()
        config.breakReminder = 3
        #expect(config.modules.isOn(.breakReminders, default: false))
        #expect(config.modules[BreakRemindersModule.every] == 3)
        config.breakReminder = nil
        #expect(!config.modules.isOn(.breakReminders, default: false))
        #expect(config.breakReminder == nil)
        config.reactionsEnabled = false
        #expect(!config.modules.isOn(.reactions, default: true))

        let defaults = BrainConfig()
        #expect(defaults.sleepDelay == 120)
        #expect(defaults.reactionsEnabled)
        #expect(defaults.breakReminder == nil)
        #expect(!defaults.mirroringPaused)
        #expect(defaults.modules[SleepModule.fallAsleepAfter] == 120)
        #expect(defaults.modules[SleepModule.bedtime])
        #expect(defaults.modules[SleepModule.bedtimeStart] == 1380)
        #expect(defaults.modules[SleepModule.bedtimeEnd] == 360)
        #expect(!defaults.modules[PettingModule.purr])
        #expect(defaults.modules[PettingModule.purrVolume] == 0.5)
        #expect(defaults.modules[BreakRemindersModule.every] == 3000)
    }

    @Test func switchesAtTheirDefaultsChangeNothing() {
        let modules = BrainConfig().modules
        #expect(modules == ModuleSettings())
        for m in BehaviorCatalog.standardModules {
            #expect(modules.isOn(m.id, default: m.enabledByDefault) == m.enabledByDefault, "\(m.id)")
        }
    }

    @Test func modulesDeclareTheirOptions() {
        func names(_ m: some BehaviorModule) -> [String] { m.settings.map(\.name) }
        #expect(names(SleepModule()) == ["fallAsleepAfter", "bedtime", "bedtimeStart", "bedtimeEnd"])
        #expect(names(PettingModule()) == ["purr", "purrVolume"])
        #expect(names(BreakRemindersModule()) == ["every"])
        #expect(SleepModule().settings.map(\.shownWhen) == [nil, nil, "bedtime", "bedtime"])
        #expect(PettingModule().settings.map(\.defaultValue) == [.bool(false), .number(0.5)])
        #expect(SleepModule().settings.map(\.defaultValue) == [.number(120), .bool(true), .number(1380), .number(360)])
        #expect(BreakRemindersModule().settings.map(\.defaultValue) == [.number(3000)])
    }

    @Test func settingsListEveryFeatureOnceInAReadableOrder() {
        let switchable: [ModuleID] = BehaviorCatalog.standard.modules.filter { $0.switchable }.map { $0.id }
        let shown: [ModuleID] = BehaviorCatalog.standard.settingsOrder.map { $0.id }
        #expect(Set(shown) == Set(switchable))
        #expect(shown.count == switchable.count)
        // Sleep and the routines of an absent cat first, the seasons last.
        let first: [ModuleID] = Array(shown.prefix(2)), last: [ModuleID] = Array(shown.suffix(2))
        #expect(first == [ModuleID.sleep, ModuleID.routines])
        #expect(last == [ModuleID.christmas, ModuleID.newYear])
        #expect(SleepModule().summary.hasPrefix("Naps"))
    }

    @Test func settingShownForOneChoice() {
        let mode = SettingKey<Double>(ModuleID("probe"), "mode", default: 0)
        let level = SettingKey<Double>(ModuleID("probe"), "level", default: 0.5)
        let extra = SettingKey<Bool>(ModuleID("probe"), "extra", default: false)
        let note = SettingKey<Double>(ModuleID("probe"), "note", default: 1)
        let specs = [
            SettingSpec(mode, title: "Mode", kind: .choice([("A", 0), ("B", 1), ("Custom", 2)])),
            SettingSpec(level, title: "Level", kind: .slider(0...1), shownWhen: mode, equals: 2),
            SettingSpec(extra, title: "Extra"),
            SettingSpec(note, title: "Note", kind: .slider(0...1), shownWhen: extra),
        ]
        var s = ModuleSettings()
        #expect(!s.shows(specs[1], in: specs))
        #expect(!s.shows(specs[3], in: specs))
        #expect(s.shows(specs[0], in: specs))
        s[mode] = 2
        s[extra] = true
        #expect(s.shows(specs[1], in: specs))
        #expect(s.shows(specs[3], in: specs))
        s[mode] = 1
        #expect(!s.shows(specs[1], in: specs))
    }
}

/// A feature can't quietly fall to the bottom of Settings › Behavior, and the trace format names
/// every pose channel.
@Suite struct FrictionTests {
    private struct Extra: BehaviorModule {
        var id: ModuleID { ModuleID("extra") }
        var title: String { "Extra" }
        var summary: String { "Test-only." }
        func register(into catalog: inout CatalogBuilder) {}
    }

    @Test func aFeatureWithoutASettingsPlaceIsReported() {
        #expect(BehaviorCatalog.settingsOrderProblems(BehaviorCatalog.standardModules + [Extra()])
                == ["extra has no place in Settings › Behavior (BehaviorCatalog.settingsRanking)"])
        #expect(BehaviorCatalog.settingsOrderProblems(BehaviorCatalog.standardModules).isEmpty)
    }

    @Test func everyPoseChannelIsInTheTraceFormat() {
        let listed = GoldenFormat.columns + GoldenFormat.added.map(\.key)
        for k in Pose.scalarChannels {
            #expect(listed.filter { $0 == k }.count == 1, "\(k) must be in GoldenFormat.columns or .added, once")
        }
        #expect(listed.count == Pose.scalarChannels.count)
    }
}
