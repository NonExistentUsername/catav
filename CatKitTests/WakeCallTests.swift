import Foundation
import Testing
@testable import CatKit

// Test-only module: from t = 30 it calls the cat up for a mode of its own.
private extension ModuleID { static let tester = ModuleID("tester") }
private extension Mode { static let up = Mode("up") }
private struct CallerProjection: Projection {
    mutating func tick(_ facts: inout BrainFacts, at t: TimeInterval) {
        if t >= 30 { facts.wakeCalls.insert(.tester) } else { facts.wakeCalls.remove(.tester) }
    }
}
private struct CallerModule: BehaviorModule {
    var id: ModuleID { .tester }
    var title: String { "Tester" }
    var summary: String { "Calls the cat up." }
    func register(into catalog: inout CatalogBuilder) {
        catalog.add(projection: CallerProjection())
        catalog.add(ModeSpec(id: .up, parent: .awake,
                             entries: [Entry(when: When("called") { f, _ in f.wakeCalls.contains(.tester) }, rank: .rest.above(.asleep, .routine, .watchingVideo).below(.newYearsEve))]))
    }
}

@Suite struct WakeCallTests {
    private func cat(napAt: TimeInterval? = nil) -> TestCat {
        var c = BrainConfig()
        c.sleepDelay = 12
        let cat = TestCat(catalog: CatalogBuilder.build(BehaviorCatalog.standardModules + [CallerModule()]), config: c, fps: 10)
        if let napAt { cat.nap(at: napAt) }
        cat.run(until: 32)
        return cat
    }
    private func mode(_ cat: TestCat, at t: TimeInterval) -> Mode { cat.frames.min { abs($0.t - t) < abs($1.t - t) }!.output.mode }

    @Test func aWakeCallLetsAModuleTakeTheCat() {
        let c = cat()
        #expect(mode(c, at: 25) == .asleep)
        #expect(mode(c, at: 31) == .up)
    }

    @Test func anOffModulesWakeCallIsIgnored() {
        var c = BrainConfig()
        c.modules.set(.tester, on: false)
        let brain = CatBrain(geometry: .make(.ansi), config: c, seed: 1, start: 0,
                             catalog: CatalogBuilder.build(BehaviorCatalog.standardModules + [CallerModule()]))
        _ = brain.tick(at: 31)
        #expect(brain.facts.wakeCalls.isEmpty)
    }

    @Test func napNowIgnoresWakeCalls() {   // Review Focus 4 (engine plan)
        let c = cat(napAt: 20)
        #expect(mode(c, at: 31) == .asleep)
    }
}
