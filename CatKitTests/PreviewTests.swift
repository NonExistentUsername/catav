import Foundation
import QuartzCore
import Testing
@testable import CatKit

/// Test-only: a module that declares `previews` and registers nothing.
struct TestPreviewModule: BehaviorModule {
    var id: ModuleID { ModuleID("previewTest") }
    var title: String { "Preview test" }
    var summary: String { "Test-only." }
    let previews: [BehaviorPreview]
    func register(into catalog: inout CatalogBuilder) {}
}

@MainActor
@Suite struct PreviewTests {
    private func manualView(_ config: BrainConfig = BrainConfig()) -> CatView {
        CatView(geometry: .make(.ansi), theme: .ink, config: config, clock: .manual)
    }

    @Test func skipAdvancesTheBrainBySeconds() {
        var c = BrainConfig()
        c.sleepDelay = 20
        let view = manualView(c)
        let t0 = view.currentTime
        view.skip(30)
        #expect(abs(view.currentTime - t0 - 30) < 1e-6)
        #expect(view.mode == .asleep)
    }

    @Test func liveSkipContinuesFromTheSkippedTime() {
        let view = CatView(geometry: .make(.ansi), theme: .ink, config: BrainConfig(), clock: .live)
        view.skip(10)
        #expect(abs(view.currentTime - (CACurrentMediaTime() + 10)) < 0.5)
    }

    @Test func hooksSeeEveryStep() {
        let view = manualView()
        var before = 0, frames = 0
        view.beforeStep = { _ in before += 1 }
        view.onFrame = { _, _ in frames += 1 }
        view.advance(by: 1, fps: 30)
        view.skip(2)
        #expect(abs(before - 50) <= 1)
        #expect(before == frames)
    }

    @Test func aFixedSeedPlaysTheSame() {
        func run() -> [String] {
            let view = CatView(geometry: .make(.ansi), theme: .ink, config: BrainConfig(), clock: .live, seed: 7)
            var started: [String] = []
            view.onFrame = { _, out in if let a = out.startedActivity { started.append(a.name) } }
            view.skip(600)
            return started
        }
        let a = run(), b = run()
        #expect(!a.isEmpty)
        #expect(a == b)
        for _ in 0..<4 { #expect(run() == a) }
    }

    @Test func previewProblemsAreCaught() {
        func scene(_ id: String, skip: TimeInterval = 0, length: TimeInterval = 5,
                   shows: [PreviewTarget] = [.mode(.idle)]) -> BehaviorPreview {
            BehaviorPreview(id: id, title: id, when: "", skip: skip, length: length, shows: shows)
        }
        let duplicate = CatalogBuilder.problems([TestPreviewModule(previews: [scene("x"), scene("x")])])
        #expect(duplicate.contains("duplicate preview x"))
        let long = CatalogBuilder.problems([TestPreviewModule(previews: [scene("x", skip: 901)])])
        #expect(long.contains("preview x: skip over 15 minutes"))
        let short = CatalogBuilder.problems([TestPreviewModule(previews: [scene("x", length: 0)])])
        #expect(short.contains("preview x: no length"))
        let empty = CatalogBuilder.problems([TestPreviewModule(previews: [scene("x", shows: [])])])
        #expect(empty.contains("preview x: shows nothing"))
        let standard = CatalogBuilder.problems(BehaviorCatalog.standardModules)
        #expect(!standard.contains { $0.contains("preview") })
    }
}

@MainActor
@Suite struct PreviewPlayerTests {
    private func player(_ p: BehaviorPreview, of module: ModuleID, options: ModuleSettings = ModuleSettings()) -> PreviewPlayer {
        PreviewPlayer(p, of: module, options: options, theme: .ink, geometry: .make(.ansi), clock: .manual)
    }

    /// Advances the player's view to scene time `t` at 30 fps.
    private func run(_ player: PreviewPlayer, to t: TimeInterval) {
        let d = t - player.sceneTime
        if d > 0 { player.view.advance(by: d, fps: 30) }
    }

    @Test func sandboxRunsOnlyThePreviewedFeature() {
        var options = ModuleSettings()
        options.set(.christmas, on: true)
        options[ChristmasModule.when] = 2
        options[RoutinesModule.often] = 2
        options.set(.sleep, on: true)
        let p = BehaviorPreview(id: "eat", title: "", when: "", length: 5, shows: [.mode(.idle)])
        let c = PreviewPlayer.config(for: p, of: .routines, options: options)
        #expect(c.modules.isOn(RoutinesModule()))
        #expect(c.modules[RoutinesModule.often] == 2)
        for m in BehaviorCatalog.standard.modules where m.switchable && m.id != .routines {
            #expect(!c.modules.isOn(m.id, default: m.enabledByDefault), "\(m.id) should be off")
        }
    }

    @Test func sceneSetupGoesOnTopOfTheOptions() {
        var options = ModuleSettings()
        options[SleepModule.fallAsleepAfter] = 900
        let p = BehaviorPreview(id: "nap", title: "", when: "", setup: { $0.sleepDelay = 30 }, length: 5, shows: [.mode(.idle)])
        #expect(PreviewPlayer.config(for: p, of: .sleep, options: options).sleepDelay == 30)
    }

    @Test func playerFiresStepsAtTheirTimes() {
        let p = BehaviorPreview(id: "nap", title: "", when: "", steps: [.send(NapRequested(), at: 2)], length: 5, shows: [.mode(.asleep)])
        let pl = player(p, of: .sleep)
        pl.start()
        run(pl, to: 1.9)
        #expect(pl.view.mode != .asleep)
        run(pl, to: 2.5)
        #expect(pl.view.mode == .asleep)
        #expect(pl.reached == 1)
        #expect(pl.isDone)
    }

    @Test func targetsAreMetInOrder() {
        let p = BehaviorPreview(id: "napAndWake", title: "", when: "", steps: [.send(NapRequested(), at: 2)] + PreviewStep.key(.j, "j", at: 4),
                        length: 6, shows: [.mode(.asleep), .mode(.typing)])
        let pl = player(p, of: .sleep)
        pl.start()
        run(pl, to: 1.9)
        #expect(pl.reached == 0)   // nothing counts before asleep, the first target
        run(pl, to: 5)
        #expect(pl.reached == 2)
    }

    private var garland: BehaviorPreview {
        BehaviorPreview(id: "garland", title: "", when: "",
                steps: [.send(LocalTime(month: 12, day: 28, secondsIntoDay: 43200, southern: false), at: 0.1)],
                length: 10, shows: [.prop(.garland)])
    }

    @Test func optionsChangeWithoutRestart() {
        let pl = player(garland, of: .newYear)
        pl.start()
        run(pl, to: 3)
        #expect(pl.reached == 1)
        var options = ModuleSettings()
        options[NewYearModule.colors] = 1
        pl.setOptions(options)
        #expect(pl.sceneTime >= 3 - 1e-9)
        run(pl, to: 4)
        #expect(pl.reached == 1)
        #expect(pl.view.config.modules[NewYearModule.colors] == 1)
        #expect(pl.sceneTime >= 4 - 1e-9)
    }

    @Test func anOptionCanTakeAwayWhatTheSceneShows() {
        let pl = player(garland, of: .newYear)
        pl.start()
        run(pl, to: 3)
        var options = ModuleSettings()
        options[NewYearModule.garlands] = false
        pl.setOptions(options)
        var lastHasGarland = true
        pl.view.onFrame = { _, out in lastHasGarland = out.props.contains { $0.id == .garland } }
        run(pl, to: 5)
        #expect(!lastHasGarland)
    }

    @Test func playerIsReleasedWithItsView() {
        weak var p: PreviewPlayer?
        weak var v: CatView?
        autoreleasepool {   // AppKit autoreleases views; the pool shows what's left is a real retain
            let pl = player(garland, of: .newYear)
            pl.start()
            pl.view.advance(by: 1, fps: 30)
            p = pl
            v = pl.view
        }
        #expect(p == nil)
        #expect(v == nil)
    }

    @Test func previewLeavesTheRealCatAlone() {
        let real = CatView(geometry: .make(.ansi), theme: .ink, config: BrainConfig(), clock: .manual)
        real.advance(by: 1, fps: 30)
        let modeBefore = real.mode
        let p = BehaviorPreview(id: "eat", title: "", when: "", steps: [.play(.eatMeal, at: 0.5)], length: 31,
                        shows: [.activity(.eatMeal)])
        let pl = player(p, of: .routines)
        pl.start()
        run(pl, to: 31)
        #expect(pl.isDone)
        #expect(real.brain.facts[Routines.self].last.isEmpty)
        #expect(real.mode == modeBefore)
    }
}

@MainActor
@Suite struct PreviewOptionFollowUpTests {
    /// Custom → Sync while the glow plays: Sync follows the scene's (still running) readings, so the
    /// keyboard keeps glowing instead of going dark (the app sends a fresh reading on entering Sync).
    @Test func switchingTheBacklightToSyncKeepsTheGlow() {
        let module = KeyboardBacklightModule()
        let glow = module.previews.first { $0.id == "glow" }!
        var options = ModuleSettings()
        options[KeyboardBacklightModule.mode] = 2
        options[KeyboardBacklightModule.brightness] = 0.5
        let pl = PreviewPlayer(glow, of: module.id, options: options, theme: .ink, geometry: .make(.ansi), clock: .manual)
        pl.start()
        pl.view.advance(by: 6, fps: 30)
        options[KeyboardBacklightModule.mode] = 0
        pl.setOptions(options)
        var glowing = false
        pl.view.onFrame = { _, out in glowing = out.props.contains { $0.id == .keyboardBacklight } }
        pl.view.advance(by: 2, fps: 30)
        #expect(glowing)
        pl.view.advance(by: 60, fps: 10)
        #expect(glowing)   // and still a minute later
    }
}
