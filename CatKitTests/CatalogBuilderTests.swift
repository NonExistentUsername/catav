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
private struct NookBoxSource: PropSource {
    var props: [PropID] { [nookBox] }
    func props(_ facts: BrainFacts, at t: TimeInterval) -> [PropState] { [] }
}
@MainActor private final class NookBoxDrawing: PropDrawing {
    let back: CALayer = CALayer()
    var front: CALayer? { nil }
    func apply(_ pose: PropPose) {}
}

/// The nook module's parts in its natural order, or each part before what it depends on.
private func nookModule(reversed: Bool) -> TestModule {
    TestModule("nook") { catalog in
        var steps: [(inout CatalogBuilder) -> Void] = [
            { $0.add(ModeSpec(id: nook, parent: .awake)) },
            { $0.add(Transition(to: nook, when: PointerInRightEdge(), priority: .ambient - 50)) },
            { $0.add(chirp) },
            { $0.add(prop: PropSpec(id: nookBox) { _ in NookBoxDrawing() }) },
            { $0.add(propSource: NookBoxSource()) },
            { $0.add(layer: layer("nookBase")) },
            { $0.add(layer: layer("nookDip"), after: "nookBase") },
        ]
        if reversed { steps.reverse() }
        for step in steps { step(&catalog) }
    }
}

@Suite struct CatalogBuilderTests {
    @Test func partsInAnyOrderBuildTheSameCatalog() {
        let natural = CatalogBuilder.build([CoreModule(), nookModule(reversed: false)])
        let reversed = CatalogBuilder.build([CoreModule(), nookModule(reversed: true)])
        #expect(reversed.activities.map(\.name) == natural.activities.map(\.name))
        #expect(reversed.layers.map(\.name) == natural.layers.map(\.name))
        #expect(reversed.modes.transitions.map(\.to) == natural.modes.transitions.map(\.to))
        #expect(natural.layers.map(\.name).suffix(2) == ["nookBase", "nookDip"])
        #expect(reversed.owner(of: nook) == ModuleID("nook"))
        #expect(reversed.owner(of: chirp) == ModuleID("nook"))
        #expect(reversed.modes.transitions.first { $0.to == nook }?.owner == ModuleID("nook"))
        #expect(reversed.owners.propSources == [ModuleID("nook")])
    }

    @Test func allProblemsAreReportedTogether() {
        let broken = TestModule("broken") { catalog in
            catalog.add(layer: layer("stray"), after: "nowhere")
            catalog.add(.groom)   // core has it already
        }
        let problems = CatalogBuilder.problems([CoreModule(), broken])
        #expect(problems.contains { $0.contains("stray") && $0.contains("nowhere") })
        #expect(problems.contains("duplicate activity groom"))
    }

    @Test func duplicateModuleIDsAreRejected() {
        #expect(CatalogBuilder.problems([CoreModule(), TestModule("core")]) == ["duplicate module core"])
    }

    @Test func aTransitionToAModeNoModuleRegistersIsRejected() {
        let stray = TestModule("stray") { $0.add(Transition(to: nook, when: PointerInRightEdge(), priority: .ambient - 50)) }
        let problems = CatalogBuilder.problems([CoreModule(), stray])
        #expect(problems.count == 1)
        #expect(problems.first?.contains("nook") == true)
    }

    /// Review Focus 4: an anchor resolves once every module has registered, whatever the module order.
    @Test func layerAnchoredToALaterModulesLayerResolves() {
        let a = TestModule("a") { $0.add(layer: layer("a"), after: "b") }
        let b = TestModule("b") { $0.add(layer: layer("b")) }
        let catalog = CatalogBuilder.build([CoreModule(), a, b])
        #expect(catalog.layers.map(\.name) == LayerSpec.standard.map(\.name) + ["b", "a"])
    }

    @Test func standardIsCorePlusPopcorn() {
        let std = BehaviorCatalog.standard
        #expect(std.modules.map(\.id) == [.core, .popcorn])
        #expect(std.owner(of: Mode.watchingVideo) == .popcorn)
        #expect(std.owner(of: Mode.typing) == .core)
        #expect(std.owner(of: Activity.groom) == .core)
        #expect(std.owner(of: Activity.eatPopcorn) == .popcorn)
        #expect(std.modes.transitions.filter { $0.owner == .popcorn }.map(\.to) == [.watchingVideo])
        #expect(std.owners.reactions == [.core, .core, .core])
        #expect(std.owners.propSources == [.popcorn])
    }

    /// A mode's entries become transitions owned by the module that registered the mode.
    @Test func entriesAreOwnedByTheirModesModule() {
        let cave = Mode("cave")
        let entry = Entry(when: When("Never") { _, _ in false }, priority: .ambient - 50)
        let module = TestModule("cave") { $0.add(ModeSpec(id: cave, parent: .awake, entries: [entry])) }
        let catalog = CatalogBuilder.build([CoreModule(), module])
        #expect(catalog.modes.transitions.first { $0.to == cave }?.owner == ModuleID("cave"))
        #expect(catalog.modes.transitions.first { $0.to == .typing }?.owner == .core)
    }

    /// `adding(…)` keeps the modules and who owns what; the parts it adds are core's.
    @Test func addingKeepsOwnersAndGivesNewPartsToCore() {
        let added = BehaviorCatalog.standard.adding(reaction: NudgeEveryTick())
            .adding(prop: PropSpec(id: nookBox) { _ in NookBoxDrawing() }).adding(propSource: NookBoxSource())
            .adding(chirp)
        #expect(added.modules.map(\.id) == [.core, .popcorn])
        #expect(added.owner(of: Mode.watchingVideo) == .popcorn)
        #expect(added.owner(of: Activity.eatPopcorn) == .popcorn)
        #expect(added.owner(of: chirp) == .core)
        #expect(added.owners.reactions == [.core, .core, .core, .core])
        #expect(added.owners.propSources == [.popcorn, .core])
    }

    /// Today's catalog, part for part: the builder reproduces every order that affects behavior.
    @Test func standardKeepsTodaysOrders() {
        let std = BehaviorCatalog.standard
        #expect(std.activities.map(\.name) == [
            "lookAround", "earTwitch", "groom", "stretch", "yawn", "tailCurl", "sitShift", "slowBlink", "wave",
            "eatPopcorn", "refillPopcorn",
        ])
        #expect(std.projections.map { "\(type(of: $0))" } == [
            "KeyboardProjection", "PointerProjection", "SystemProjection", "RequestsProjection", "PopcornProjection",
        ])
        #expect(std.reactions.map { "\(type(of: $0))" } == ["EnterTapRule", "DeleteSpreeRule", "LandingRule"])
        #expect(std.clips.count == 19)
        #expect(std.props.keys.map(\.name) == ["popcornBucket"])
        #expect(std.modes.specs.map(\.id) == ModeTree.standard.specs.map(\.id) + [.watchingVideo])
        #expect(std.modes.transitions.map(\.priority) == (ModeTree.standard.transitions.map(\.priority) + [.rest + 20]).sorted(by: >))
    }
}
