import CoreGraphics
import Foundation
import Testing
@testable import CatKit

/// Test-only: the pointer is near the canvas's right edge.
struct PointerInRightEdge: Condition {
    func holds(_ f: BrainFacts, at t: TimeInterval) -> Bool { (f.lastPointer?.x ?? 0) > 180 }
}

/// Test-only: ears laid well back.
struct EarsBackPose: PoseStrategy {
    func basePose(_ ctx: PoseContext) -> (pose: Pose, paws: [Paw: CGPoint]) {
        var (b, paws) = NeutralPose().basePose(ctx)
        b.earL = -0.6
        return (b, paws)
    }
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
struct AppSwitched: Stimulus { var category: Int }

struct FrontApp: Fact {
    var category = 0
    static let initial = FrontApp()
}

struct FrontAppProjection: Projection {
    mutating func receive(_ stimulus: any Stimulus, _ facts: inout BrainFacts, at t: TimeInterval) {
        if let s = stimulus as? AppSwitched { facts[FrontApp.self].category = s.category }
    }
}

struct InCodeEditor: Condition {
    func holds(_ f: BrainFacts, at t: TimeInterval) -> Bool { f[FrontApp.self].category == 1 }
}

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
                                             priority: .ambient - 40)]))
        catalog.add(Self.zoom)
        catalog.add(projection: ShakeProjection())
    }
}

/// Behavior in the domain's own words, and proof that new behaviors plug in with one definition each.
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

    /// A new mode: one spec and one transition, no other code changed.
    @Test func aNewModePlugsIn() {
        let watching = Mode("watchingCorner")
        let custom = BehaviorCatalog.standard.modes
            .adding(ModeSpec(id: watching, parent: .awake, traits: [UsesPose(EarsBackPose()), FrameRatePreference.active, StatusText("Watching")]))
            .adding(transition: Transition(to: watching, when: PointerInRightEdge(), priority: .ambient - 50))   // below drowsy, above idle
        let cat = TestCat(catalog: .standard.with(modes: custom))
        cat.run(until: 0)
        #expect(cat.mode == .idle)
        cat.pointer(CGPoint(x: 190, y: 50), at: 1)
        cat.run(until: 2)
        #expect(cat.mode == watching)
        #expect(abs(cat.pose.earL - -0.6) < 0.05)
        #expect(custom.resolved(cat.mode)[StatusText.self].text == "Watching")
        #expect(custom.resolved(cat.mode)[FrameRatePreference.self] == .active)
        #expect(custom.resolved(cat.mode)[UsesGaze.self].strategy is LookNowhere)          // inherited from the root
        #expect(BehaviorCatalog.standard.modes.transitions.count == 11)              // the standard tree is untouched
    }

    /// A new activity: one value and its clip, no other code changed.
    @Test func aNewActivityPlugsIn() throws {
        let chirp = Activity(name: "chirp", weight: 1000, sleepyWeight: 1000, clip: ClipSpec("chirp") { _ in
            Clip(duration: 1, keys: [ClipKey(0), ClipKey(0.5, [.earL: -0.5]), ClipKey(1)])
        })
        let cat = TestCat(catalog: .standard.adding(chirp))
        let frames = cat.run(until: 40)
        let i = try #require(frames.firstIndex { $0.output.startedActivity == chirp })
        #expect(frames[i + 15].pose.earL < -0.4)   // 0.5 s into the clip
        #expect(!BehaviorCatalog.standard.activities.contains(chirp))   // the standard catalog is untouched
    }

    /// A new kind of motion and its own trait: one layer and one trait, no other code changed.
    @Test func aNewLayerAndTraitPlugIn() {
        let watching = Mode("watchingCorner")
        let tree = BehaviorCatalog.standard.modes
            .adding(ModeSpec(id: watching, parent: .awake, traits: [HeadDip(amount: 2)]))
            .adding(transition: Transition(to: watching, when: PointerInRightEdge(), priority: .ambient - 50))
        let without = BehaviorCatalog.standard.with(modes: tree)
        let with = without.adding(layer: LayerSpec(name: "headDip") { _, _ in HeadDipLayer() }, before: "paws")
        let a = TestCat(catalog: with), b = TestCat(catalog: without)
        a.pointer(CGPoint(x: 190, y: 50), at: 1)
        b.pointer(CGPoint(x: 190, y: 50), at: 1)
        a.run(until: 0.5); b.run(until: 0.5)
        #expect(abs(a.pose.headOffset.dy - b.pose.headOffset.dy) < 1e-9)           // idle: the trait is 0
        a.run(until: 2); b.run(until: 2)
        #expect(a.mode == watching)
        #expect(abs((a.pose.headOffset.dy - b.pose.headOffset.dy) - 2) < 1e-9)     // watchingCorner: dips by 2
    }

    /// A new sense: a stimulus, its fact, a condition, a reaction and a mode, each added with one definition.
    @Test func aNewSensePlugsIn() {
        let codeFocus = Mode("codeFocus")
        let tree = BehaviorCatalog.standard.modes
            .adding(ModeSpec(id: codeFocus, parent: .awake, traits: []))
            .adding(transition: Transition(to: codeFocus, when: InCodeEditor(), priority: .ambient - 50))
        let catalog = BehaviorCatalog.standard.with(modes: tree)
            .adding(projection: FrontAppProjection())
            .adding(reaction: GlanceOnSwitch(), clips: [GlanceOnSwitch.glance.clipSpec])
        let cat = TestCat(catalog: catalog)
        cat.run(until: 1)
        #expect(cat.mode == .idle)
        cat.send(AppSwitched(category: 1), at: 1)
        cat.run(until: 1.1)
        #expect(cat.gestures.contains(GlanceOnSwitch.glance))
        #expect(cat.mode == codeFocus)
        cat.send(AppSwitched(category: 0), at: 2)
        cat.run(until: 2.1)
        #expect(cat.mode == .idle)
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
