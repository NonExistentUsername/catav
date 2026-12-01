import CoreGraphics
import Testing
@testable import CatKit

@Suite struct ForelegTests {
    let rig = ForelegRig.standard, sh = CGPoint(x: 84, y: 102)

    @Test func pawIsReachedAndWristSitsBehindIt() {
        let s = ForelegSolver.solve(shoulder: sh, paw: CGPoint(x: 70, y: 135), side: .left, rig: rig)
        #expect(s.paw.distance(to: CGPoint(x: 70, y: 135)) < 0.01)
        #expect(abs(s.wrist.distance(to: s.paw) - rig.wristToPaw) < 0.01)
    }

    @Test func forearmForeshortensNearTheBodyAndExtendsWhenReaching() {
        let rest = ForelegSolver.solve(shoulder: sh, paw: CGPoint(x: 89, y: 110.5), side: .left, rig: rig)
        let far = ForelegSolver.solve(shoulder: sh, paw: CGPoint(x: 40, y: 140), side: .left, rig: rig)
        #expect(rest.forearmScale >= 0.55 && rest.forearmScale < 0.7)
        #expect(far.forearmScale > 0.95 && far.forearmScale <= 1)
    }

    @Test func elbowBendsOutward() {
        let l = ForelegSolver.solve(shoulder: sh, paw: CGPoint(x: 86, y: 120), side: .left, rig: rig)
        let r = ForelegSolver.solve(shoulder: CGPoint(x: 116, y: 102), paw: CGPoint(x: 114, y: 120), side: .right, rig: rig)
        #expect(l.elbow.x < min(sh.x, l.wrist.x) && r.elbow.x > max(116, r.wrist.x))
    }

    @Test func clipsMatchTodayOnStandardLayoutAndFollowAMovedFace() {
        let std = Activity.groom.clipSpec.clip(for: .standard).sample(at: 0.95)
        #expect(std.pawR!.distance(to: CGPoint(x: 104, y: 83.5)) < 0.001) // today's golden value
        var moved = CatLayout.standard
        moved.mouth = moved.mouth + CGPoint(x: 6, y: 4)
        let m = Activity.groom.clipSpec.clip(for: moved).sample(at: 0.95)
        #expect(m.pawR!.distance(to: CGPoint(x: 110, y: 87.5)) < 0.001)
    }

    // Beyond the brief: other clips keep today's points on the standard layout.
    @Test func waveKneadAndStretchKeepTodaysPoints() {
        #expect(Activity.wave.clipSpec.clip().sample(at: 0.35).pawR!.distance(to: CGPoint(x: 139, y: 66)) < 0.001)
        #expect(ClipSpec.knead.clip().sample(at: 0).pawL!.distance(to: CGPoint(x: 89, y: 113.5)) < 0.001)
        #expect(Activity.stretch.clipSpec.clip().sample(at: 2.8 * 0.48).pawR!.distance(to: CGPoint(x: 122, y: 128)) < 0.001)
    }
}
