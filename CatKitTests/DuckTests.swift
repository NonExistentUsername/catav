import CoreGraphics
import Foundation
import QuartzCore
import Testing
@testable import CatKit

@Suite struct DuckTests {
    private static let hide = Activity(name: "hideProbe", weight: 0, sleepyWeight: 0, wakes: false,
                                       clip: ClipSpec("hideProbe") { _ in
        Clip(duration: 1, keys: [ClipKey(0), ClipKey(0.5, [.duck: 1]), ClipKey(1)])
    })

    @Test func duckIsAClipChannel() {
        let cat = TestCat(catalog: BehaviorCatalog.standard.adding(Self.hide), fps: 20)
        cat.play(Self.hide, at: 1)
        cat.run(until: 2.5)
        let at = { (t: TimeInterval) in cat.frames.min { abs($0.t - t) < abs($1.t - t) }!.pose.duck }
        #expect(abs(at(1.5) - 1) < 0.05)
        #expect(at(2.4) < 0.01)
    }

    @MainActor @Test func duckHidesTheCatBehindTheKeyboard() {   // Review Focus 5 (engine plan)
        let r = CatRenderer(geometry: .make(.ansi), theme: .ink)
        let fresh = r.headPosition
        #expect(r.upperMask == nil)
        var pose = Pose()
        pose.duck = 1
        r.apply(pose)
        #expect(abs(r.headPosition.y - fresh.y - CatRenderer.duckDistance) < 0.01
                || abs(fresh.y - r.headPosition.y - CatRenderer.duckDistance) < 0.01)   // root space may be flipped
        let top = CatLayout.standard.keyboardBase(.make(.ansi)).minY
        #expect(abs((r.upperMask?.maxY ?? 0) - (top + 1.5)) < 0.01)
        // Ducked all the way, even the ear tips are below the keyboard's top edge.
        #expect(CatLayout.standard.earPivotL.y - 30 + CatRenderer.duckDistance > top)
        pose.duck = 0
        r.apply(pose)
        #expect(r.upperMask == nil)
        #expect(r.headPosition == fresh)
    }
}
