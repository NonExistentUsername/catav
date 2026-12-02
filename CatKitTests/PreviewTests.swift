import Foundation
import QuartzCore
import Testing
@testable import CatKit

/// Test-only: a module that declares `previews` and registers nothing.
struct TestPreviewModule: BehaviorModule {
    var id: ModuleID { ModuleID("previewTest") }
    var title: String { "Preview test" }
    var summary: String { "Test-only." }
    let previews: [Preview]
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
                   shows: [PreviewTarget] = [.mode(.idle)]) -> Preview {
            Preview(id: id, title: id, when: "", skip: skip, length: length, shows: shows)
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
