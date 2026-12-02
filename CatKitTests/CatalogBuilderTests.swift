import Foundation
import QuartzCore
import Testing
@testable import CatKit

/// Test-only: a module whose parts are whatever `parts` registers.
private struct TestModule: BehaviorModule {
    let id: ModuleID
    var title: String { id.name }
    var summary: String { "Test-only." }
    let parts: @Sendable (inout CatalogBuilder) -> Void

    init(_ name: String, _ parts: @escaping @Sendable (inout CatalogBuilder) -> Void = { _ in }) {
        id = ModuleID(name)
        self.parts = parts
    }

    func register(into catalog: inout CatalogBuilder) { parts(&catalog) }
}

private func layer(_ name: String) -> LayerSpec { LayerSpec(name: name) { _, _ in HeadDipLayer() } }

// Test-only parts of a small module: a mode and its transition, an activity, a prop and two layers.
private let nook = Mode("nook")
private let nookBox = PropID("nookBox")
private let chirp = Activity(name: "chirp", weight: 1, sleepyWeight: 1, clip: stubClip("chirp"))
private struct NookBox: Prop {
    var id: PropID { nookBox }
    func state(_ facts: BrainFacts, at t: TimeInterval) -> Double? { nil }
    @MainActor func makeDrawing(_ scene: PropScene) -> any PropDrawing { NookBoxDrawing() }
}
@MainActor private final class NookBoxDrawing: PropDrawing {
    let parts = [PropPart(anchor: .scene, layer: CALayer())]
    func apply(_ pose: PropPose) {}
}

/// Test-only: a rule that can play `gesture` (and never does).
private struct Plays: ReactionRule {
    let gesture: Gesture
    var gestures: [Gesture] { [gesture] }
}

/// The nook module's parts in its natural order, or each part before what it depends on.
private func nookModule(reversed: Bool) -> TestModule {
    TestModule("nook") { catalog in
        var steps: [(inout CatalogBuilder) -> Void] = [
            { $0.add(ModeSpec(id: nook, parent: .awake)) },
            { $0.add(Transition(to: nook, when: PointerInRightEdge(), priority: .ambient - 50)) },
            { $0.add(chirp) },
            { $0.add(prop: NookBox()) },
            { $0.add(layer: layer("nookBase")) },
            { $0.add(layer: layer("nookDip"), after: "nookBase") },
        ]
        if reversed { steps.reverse() }
        for step in steps { step(&catalog) }
    }
}

@Suite struct CatalogBuilderTests {
    @Test func partsInAnyOrderBuildTheSameCatalog() {
        let natural = CatalogBuilder.build(BehaviorCatalog.standardModules + [nookModule(reversed: false)])
        let reversed = CatalogBuilder.build(BehaviorCatalog.standardModules + [nookModule(reversed: true)])
        #expect(reversed.activities.map(\.name) == natural.activities.map(\.name))
        #expect(reversed.layers.map(\.name) == natural.layers.map(\.name))
        #expect(reversed.modes.transitions.map(\.to) == natural.modes.transitions.map(\.to))
        #expect(natural.layers.map(\.name).suffix(2) == ["nookBase", "nookDip"])
        #expect(reversed.owner(of: nook) == ModuleID("nook"))
        #expect(reversed.owner(of: chirp) == ModuleID("nook"))
        #expect(reversed.modes.transitions.first { $0.to == nook }?.owner == ModuleID("nook"))
        #expect(reversed.owners.props == [.core, .reactions, .reactions, .popcorn, .popcorn, .headphones, .christmas, .christmas, .christmas, .newYear, .newYear, .newYear, .newYear, .newYear, .keyboardBacklight, .routines, .routines, .routines, .nightEyes, .battery, ModuleID("nook")])
    }

    @Test func allProblemsAreReportedTogether() {
        let broken = TestModule("broken") { catalog in
            catalog.add(layer: layer("stray"), after: "nowhere")
            catalog.add(.groom)   // idle life has it already
        }
        let problems = CatalogBuilder.problems(BehaviorCatalog.standardModules + [broken])
        #expect(problems.contains { $0.contains("stray") && $0.contains("nowhere") })
        #expect(problems.contains("duplicate activity groom"))
    }

    @Test func duplicateModuleIDsAreRejected() {
        #expect(CatalogBuilder.problems(BehaviorCatalog.standardModules + [TestModule("core")]) == ["duplicate module core"])
    }

    @Test func aTransitionToAModeNoModuleRegistersIsRejected() {
        let stray = TestModule("stray") { $0.add(Transition(to: nook, when: PointerInRightEdge(), priority: .ambient - 50)) }
        let problems = CatalogBuilder.problems(BehaviorCatalog.standardModules + [stray])
        #expect(problems.count == 1)
        #expect(problems.first?.contains("nook") == true)
    }

    /// One gesture played by several rules brings its clip once; a different clip under an id already
    /// taken, another gesture's or an activity's, is a problem.
    @Test func gestureClipClashesAreReported() {
        let glance = Gesture(name: "glance", clip: stubClip("glance"))
        let otherGlance = Gesture(name: "glance", clip: ClipSpec("glance") { _ in Clip(duration: 2, keys: [ClipKey(0), ClipKey(2)]) })
        let stretch = Gesture(name: "stretch", clip: stubClip("stretch"))   // Idle life's stretch activity has that clip id
        func problems(_ modules: TestModule...) -> [String] { CatalogBuilder.problems(BehaviorCatalog.standardModules + modules) }
        #expect(problems(TestModule("a") { $0.add(reaction: Plays(gesture: glance)) },
                         TestModule("b") { $0.add(reaction: Plays(gesture: glance)) }) == [])
        #expect(problems(TestModule("a") { $0.add(reaction: Plays(gesture: glance)) },
                         TestModule("b") { $0.add(reaction: Plays(gesture: otherGlance)) }) == ["duplicate clip glance"])
        #expect(problems(TestModule("a") { $0.add(reaction: Plays(gesture: stretch)) }) == ["duplicate clip stretch"])
    }

    /// Review Focus 4: an anchor resolves once every module has registered, whatever the module order.
    @Test func layerAnchoredToALaterModulesLayerResolves() {
        let a = TestModule("a") { $0.add(layer: layer("a"), after: "b") }
        let b = TestModule("b") { $0.add(layer: layer("b")) }
        let catalog = CatalogBuilder.build(BehaviorCatalog.standardModules + [a, b])
        #expect(catalog.layers.map(\.name) == BehaviorCatalog.standard.layers.map(\.name) + ["b", "a"])
    }

    @Test func standardIsTheFeatureModules() {
        let std = BehaviorCatalog.standard
        #expect(std.modules.map(\.id) == [.core, .sleep, .idleLife, .petting, .reactions, .breakReminders, .popcorn, .headphones, .christmas, .newYear, .dozing, .keyboardBacklight, .routines, .welcomeBack, .nightEyes, .battery, .music])
        #expect(std.owner(of: Mode.asleep) == .sleep)
        #expect(std.owner(of: Mode.petting) == .petting)
        #expect(std.owner(of: Mode.breakNudge) == .breakReminders)
        #expect(std.owner(of: Mode.watchingVideo) == .popcorn)
        #expect(std.owner(of: Mode.typing) == .core)
        #expect(std.owner(of: Activity.groom) == .idleLife)
        #expect(std.owner(of: Activity.wave) == .core)
        #expect(std.owner(of: Activity.eatPopcorn) == .popcorn)
        #expect(std.modes.transitions.filter { $0.owner == .popcorn }.map(\.to) == [.watchingVideo])
        #expect(std.owners.reactions == [.core, .reactions, .reactions, .reactions, .reactions, .reactions, .reactions, .headphones, .newYear, .welcomeBack, .battery])
        #expect(std.owners.props == [.core, .reactions, .reactions, .popcorn, .popcorn, .headphones, .christmas, .christmas, .christmas, .newYear, .newYear, .newYear, .newYear, .newYear, .keyboardBacklight, .routines, .routines, .routines, .nightEyes, .battery])
        let idle = ["lookAround", "earTwitch", "groom", "stretch", "yawn", "tailCurl", "sitShift", "slowBlink"]
        let names = std.activities.map(\.name)
        #expect(names.filter { idle.contains($0) } == idle)
        #expect(["wave", "eatPopcorn", "refillPopcorn"].allSatisfy(names.contains))
        #expect(names.count == 18)
    }

    /// Popcorn's menu status used to fall back to the root's text.
    @Test func watchingVideoHasItsOwnStatusText() {
        #expect(BehaviorCatalog.standard.modes.resolved(.watchingVideo)[StatusText.self].text == "Watching with you")
    }

    /// A mode's entries become transitions owned by the module that registered the mode.
    @Test func entriesAreOwnedByTheirModesModule() {
        let cave = Mode("cave")
        let entry = Entry(when: When("Never") { _, _ in false }, priority: .ambient - 50)
        let module = TestModule("cave") { $0.add(ModeSpec(id: cave, parent: .awake, entries: [entry])) }
        let catalog = CatalogBuilder.build(BehaviorCatalog.standardModules + [module])
        #expect(catalog.modes.transitions.first { $0.to == cave }?.owner == ModuleID("cave"))
        #expect(catalog.modes.transitions.first { $0.to == .typing }?.owner == .core)
    }

    /// `adding(…)` keeps the modules and who owns what; the parts it adds are core's.
    @Test func addingKeepsOwnersAndGivesNewPartsToCore() {
        let added = BehaviorCatalog.standard.adding(reaction: NudgeEveryTick())
            .adding(prop: NookBox())
            .adding(chirp)
        #expect(added.modules.map(\.id) == BehaviorCatalog.standard.modules.map(\.id))
        #expect(added.owner(of: Mode.watchingVideo) == .popcorn)
        #expect(added.owner(of: Activity.eatPopcorn) == .popcorn)
        #expect(added.owner(of: chirp) == .core)
        #expect(added.owners.reactions == [.core, .reactions, .reactions, .reactions, .reactions, .reactions, .reactions, .headphones, .newYear, .welcomeBack, .battery, .core])
        #expect(added.owners.props == [.core, .reactions, .reactions, .popcorn, .popcorn, .headphones, .christmas, .christmas, .christmas, .newYear, .newYear, .newYear, .newYear, .newYear, .keyboardBacklight, .routines, .routines, .routines, .nightEyes, .battery, .core])
    }

    /// The switches pair each reaction and prop with its owner: a catalog whose owners don't line up is rejected.
    @Test func misalignedOwnersAreRejected() async {
        await #expect(processExitsWith: .failure) {
            let std = BehaviorCatalog.standard
            _ = BehaviorCatalog(modules: std.modules, modes: std.modes, activities: std.activities,
                                clips: Array(std.clips.values), layers: std.layers, projections: std.projections,
                                reactions: std.reactions, props: std.props, owners: BehaviorCatalog.Owners())
        }
    }

    /// Today's catalog, part for part: the builder reproduces every order that affects behavior.
    @Test func standardKeepsTodaysOrders() {
        let std = BehaviorCatalog.standard
        #expect(std.activities.map(\.name) == [
            "wave", "lookAround", "earTwitch", "groom", "stretch", "yawn", "tailCurl", "sitShift", "slowBlink",
            "eatPopcorn", "refillPopcorn", "sipTea", "refillTea", "holdSparkler", "eatMeal", "wash", "litterTrip", "batPaperClip",
        ])
        #expect(std.projections.map { "\(type(of: $0))" } == [
            "KeyboardProjection", "PointerProjection", "SystemProjection", "RequestsProjection", "CalendarProjection",
            "ShortcutsProjection", "PopcornProjection",
            "HeadphonesProjection", "ChristmasProjection", "NewYearProjection", "DozeProjection", "KeyboardBacklightProjection", "RoutinesProjection",
            "WelcomeBackProjection", "NightProjection", "BatteryProjection", "MusicProjection",
        ])
        #expect(std.reactions.map { "\(type(of: $0))" } == ["LandingRule", "EnterTapRule", "DeleteSpreeRule", "CopyPasteRule", "SaveRule", "HeldKeyRule", "CapsShoutRule", "PutOnHeadphonesRule", "GlanceUpRule", "WelcomeBackRule", "PlugInRule"])
        #expect(std.clips.count == 38)
        #expect(std.props.map(\.id.name) == ["capsLockLight", "copyChip", "pasteRipple", "popcornBucket", "teaMug", "headphones", "santaHat", "fallingSnow", "settledSnow", "garland", "holidayScarf", "fireworks", "countdown", "sparkler", "keyboardBacklight", "foodBowl", "litterPuffs", "paperClip", "nightLight", "chargingBolt"])
        #expect(std.modes.transitions.map(\.priority) == std.modes.transitions.map(\.priority).sorted(by: >))
    }
}
