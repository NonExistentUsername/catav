import CoreGraphics
import Foundation
import Testing
@testable import CatKit

/// Test-only: the pointer is near the canvas's right edge.
struct PointerInRightEdge: Condition {
    func holds(_ f: BrainFacts, at t: TimeInterval) -> Bool { (f.lastPointer?.x ?? 0) > 180 }
}

/// Test-only: how far the head dips in a mode.
struct HeadDip: CatKit.Trait, Equatable {
    var amount: CGFloat
    static let standard = HeadDip(amount: 0)
}

/// Test-only: lowers the head by the mode's `HeadDip`.
struct HeadDipLayer: AnimationLayer {
    private var dip: CGFloat = 0

    mutating func enter(_ mode: ResolvedMode, from previous: ResolvedMode, _ ctx: inout AnimationContext) {
        dip = mode[HeadDip.self].amount
    }

    mutating func apply(_ frame: inout AnimationFrame, _ ctx: inout AnimationContext) {
        frame.pose.headOffset.dy += dip
    }
}

/// Test-only new sense: the frontmost app changed.
struct AppSwitched: Stimulus {}

/// Test-only: a glance when the frontmost app changes.
struct GlanceOnSwitch: ReactionRule {
    static let glance = Gesture(name: "glance", clip: ClipSpec("glance") { _ in
        Clip(duration: 0.5, keys: [ClipKey(0), ClipKey(0.25, [.earL: -0.3]), ClipKey(0.5)])
    })
    var gestures: [Gesture] { [Self.glance] }
    func react(to stimulus: any Stimulus, _ facts: BrainFacts, at t: TimeInterval) -> Gesture? {
        stimulus is AppSwitched ? Self.glance : nil
    }
}

// MARK: - A complete module, in one place (the worked example in the README)

private struct Shaken: Stimulus {}

/// What the module remembers: when the pointer was last shaken.
private struct Shake: Fact {
    var at: TimeInterval?
    static let initial = Shake()
}

private struct ShakeProjection: Projection {
    mutating func receive(_ stimulus: any Stimulus, _ facts: inout BrainFacts, at t: TimeInterval) {
        if stimulus is Shaken { facts[Shake.self].at = t }
    }
}

/// While in the zoomies mood, one zoom after another, with a pause between unless the "fast" option is on.
private struct ZoomStrategy: ActivityStrategy {
    var cancelsCurrentActivity: Bool { false }
    func tick(_ clock: inout ActivityClock, picker: inout ActivityPicker, facts: BrainFacts, at t: TimeInterval) -> Activity? {
        guard t >= clock.activityUntil else { return nil }
        let pause = facts.config.modules[ZoomiesModule.fast] ? 0 : 1.5   // the option, read from the config
        clock.activityUntil = t + ZoomiesModule.zoom.duration + pause
        return ZoomiesModule.zoom
    }
}

private extension Mode { static let zoomies = Mode("zoomies") }
private extension ModuleID { static let zoomies = ModuleID("zoomies") }

/// A whole feature: a mood that starts when the pointer is shaken, the activity it plays, and an option.
private struct ZoomiesModule: BehaviorModule {
    var id: ModuleID { .zoomies }
    var title: String { "Zoomies" }
    var summary: String { "The cat dashes about when you shake the pointer." }

    static let fast = SettingKey<Bool>(.zoomies, "fast", default: false)
    var settings: [SettingSpec] { [SettingSpec(Self.fast, title: "Faster")] }

    static let zoom = Activity(name: "zoom", weight: 0, sleepyWeight: 0, clip: ClipSpec("zoom") { _ in
        Clip(duration: 0.8, keys: [ClipKey(0), ClipKey(0.4, [.earL: -0.5, .earR: -0.5]), ClipKey(0.8)])
    })

    func register(into catalog: inout CatalogBuilder) {
        catalog.add(ModeSpec(id: .zoomies, parent: .awake, traits: [UsesActivities(ZoomStrategy())],
                             entries: [Entry(when: When("PointerShaken") { f, t in t - (f[Shake.self].at ?? -100) < 3 },
                                             rank: .ambient.below(.drowsy).above(.batteryLow))]))
        catalog.add(Self.zoom)
        catalog.add(projection: ShakeProjection())
    }
}

// MARK: - Small modules: parts the whole example doesn't use

/// A weighted activity: it joins the idle cat's random picks.
private struct ChirpModule: BehaviorModule {
    var id: ModuleID { ModuleID("chirp") }
    var title: String { "Chirp" }
    var summary: String { "Test-only." }

    static let chirp = Activity(name: "chirp", weight: 1000, sleepyWeight: 1000, clip: ClipSpec("chirp") { _ in
        Clip(duration: 1, keys: [ClipKey(0), ClipKey(0.5, [.earL: -0.5]), ClipKey(1)])
    })

    func register(into catalog: inout CatalogBuilder) { catalog.add(Self.chirp) }
}

private extension Mode { static let watchingCorner = Mode("watchingCorner") }

/// A mode with a trait of its own, and the animation layer that reads it (left out with `withLayer: false`).
private struct HeadDipModule: BehaviorModule {
    var withLayer = true
    var id: ModuleID { ModuleID("headDip") }
    var title: String { "Head dip" }
    var summary: String { "Test-only." }

    func register(into catalog: inout CatalogBuilder) {
        catalog.add(ModeSpec(id: .watchingCorner, parent: .awake, traits: [HeadDip(amount: 2)],
                             entries: [Entry(when: PointerInRightEdge(), priority: .ambient - 50)]))
        if withLayer { catalog.add(layer: LayerSpec(name: "headDip") { _, _ in HeadDipLayer() }, before: "paws") }
    }
}

/// A reaction rule: its gesture brings its own clip.
private struct GlanceModule: BehaviorModule {
    var id: ModuleID { ModuleID("glance") }
    var title: String { "Glance" }
    var summary: String { "Test-only." }

    func register(into catalog: inout CatalogBuilder) { catalog.add(reaction: GlanceOnSwitch()) }
}

/// Behavior in the domain's own words, and proof that a new behavior plugs in as one module.
@Suite struct ExtensibilityTests {
    @Test func typingThenSilenceReturnsToIdle() {
        let cat = TestCat()
        cat.type("hi", from: 0.5, every: 0.12)
        cat.run(until: 1)
        #expect(cat.mode == .typing)
        cat.run(until: 3)
        #expect(cat.mode == .idle)
        #expect(cat.gestures.isEmpty)
    }

    @Test func returnGetsAPawTap() {
        let cat = TestCat()
        cat.press(.return, at: 1)
        cat.run(until: 1.1)
        #expect(cat.gestures == [.enterTap])
    }

    /// A weighted activity in a module is picked while the cat is idle, and its clip plays.
    @Test func aModulesActivityIsPickedWhenIdle() throws {
        let cat = TestCat(catalog: CatalogBuilder.build(BehaviorCatalog.standardModules + [ChirpModule()]))
        let frames = cat.run(until: 40)
        let i = try #require(frames.firstIndex { $0.output.startedActivity == ChirpModule.chirp })
        #expect(frames[i + 15].pose.earL < -0.4)   // 0.5 s into the clip
    }

    /// A module's own trait reaches the animation through its own layer.
    @Test func aModulesLayerReadsItsModesTrait() {
        let a = TestCat(catalog: CatalogBuilder.build(BehaviorCatalog.standardModules + [HeadDipModule()]))
        let b = TestCat(catalog: CatalogBuilder.build(BehaviorCatalog.standardModules + [HeadDipModule(withLayer: false)]))
        a.pointer(CGPoint(x: 190, y: 50), at: 1)
        b.pointer(CGPoint(x: 190, y: 50), at: 1)
        a.run(until: 0.5); b.run(until: 0.5)
        #expect(abs(a.pose.headOffset.dy - b.pose.headOffset.dy) < 1e-9)           // idle: the trait is 0
        a.run(until: 2); b.run(until: 2)
        #expect(a.mode == .watchingCorner)
        #expect(abs((a.pose.headOffset.dy - b.pose.headOffset.dy) - 2) < 1e-9)     // watchingCorner: dips by 2
    }

    /// A module's reaction rule plays its gesture on its stimulus; the gesture's clip came with the rule.
    @Test func aModulesReactionPlaysItsGesture() {
        let cat = TestCat(catalog: CatalogBuilder.build(BehaviorCatalog.standardModules + [GlanceModule()]))
        cat.run(until: 1)
        cat.send(AppSwitched(), at: 1)
        cat.run(until: 1.1)
        #expect(cat.gestures.contains(GlanceOnSwitch.glance))
    }

    /// A whole module in one file: its mood, activity, sense and option. Switching it off removes it all.
    @Test func aCompleteModuleInOneFile() {
        let catalog = CatalogBuilder.build(BehaviorCatalog.standardModules + [ZoomiesModule()])
        let on = TestCat(catalog: catalog)
        on.run(until: 1)
        #expect(on.mode == .idle)
        on.send(Shaken(), at: 1)
        on.run(until: 2)
        #expect(on.mode == .zoomies)
        #expect(on.startedActivities.contains(ZoomiesModule.zoom))

        var config = BrainConfig()
        config.modules.set(.zoomies, on: false)
        let off = TestCat(catalog: catalog, config: config)
        off.send(Shaken(), at: 1)
        off.run(until: 2)
        #expect(off.mode == .idle)
        #expect(off.startedActivities.isEmpty)

        #expect(ZoomiesModule().settings.map(\.name) == ["fast"])
    }

    /// An option is read from the config: with "fast" on, the cat zooms more often.
    @Test func aModuleReadsItsOption() {
        func zooms(fast: Bool) -> Int {
            var config = BrainConfig()
            config.modules[ZoomiesModule.fast] = fast
            let cat = TestCat(catalog: CatalogBuilder.build(BehaviorCatalog.standardModules + [ZoomiesModule()]), config: config)
            cat.send(Shaken(), at: 1)
            cat.run(until: 4)
            return cat.startedActivities.filter { $0 == ZoomiesModule.zoom }.count
        }
        #expect(zooms(fast: true) > zooms(fast: false))
    }
}
