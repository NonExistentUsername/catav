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
        #expect(abs(r.headPosition.y - fresh.y - CatRenderer.duckDistance) < 0.01)   // canvas units, y down
        let top = CatLayout.standard.keyboardBase(.make(.ansi)).minY
        #expect(abs((r.upperMask?.maxY ?? 0) - (top + 1.5)) < 0.01)
        pose.duck = 0
        r.apply(pose)
        #expect(r.upperMask == nil)
        #expect(r.headPosition == fresh)
    }

    @MainActor @Test func duckKeepsTheKeyboardShadow() {
        let r = CatRenderer(geometry: .make(.ansi), theme: .ink)
        var pose = Pose()
        pose.duck = 0.5
        r.apply(pose)
        #expect(!r.keyboardShadowMasked)
    }

    @MainActor @Test func aSlightDuckDoesntCutTheRestingPaws() {
        let r = CatRenderer(geometry: .make(.ansi), theme: .ink)
        var pose = Pose()
        pose.duck = 0.002
        r.apply(pose)
        let pawBottom = CatLayout.standard.restPawL.y + 5
        #expect((r.upperMask?.maxY ?? 0) > pawBottom)
    }

    @MainActor @Test func cutMatchesTheDisplayScale() {
        let r = CatRenderer(geometry: .make(.ansi), theme: .ink)
        r.layout(bounds: CGRect(x: 0, y: 0, width: 400, height: 344), scale: 2)
        var pose = Pose()
        pose.duck = 1
        r.apply(pose)
        #expect(r.cutScale == 4)   // 2 points per canvas unit × 2 pixels per point
    }

    @MainActor @Test func fullDuckHidesTheSantaHat() {
        let r = CatRenderer(geometry: .make(.ansi), theme: .ink)
        var pose = Pose()
        pose.duck = 1
        pose.props = [PropPose(id: .santaHat, fill: 1, shown: 1, drop: 0)]
        r.apply(pose)
        let hat = r.propDrawing(.santaHat)!.parts[0].layer
        let tip = r.canvasPoint(CGPoint(x: 118, y: 8), from: hat)    // the cone's highest point
        #expect(tip.y > (r.upperMask?.maxY ?? .infinity))
    }
}
