import CoreGraphics
import Testing
@testable import CatKit

@Suite struct RigTests {
    let shoulder = CGPoint(x: 84, y: 104)

    @Test func reachableTargetIsReachedExactly() {
        let target = CGPoint(x: 70, y: 128)
        let s = TwoBoneIK.solve(shoulder: shoulder, target: target, upper: 16, lower: 17, bendOutward: .left, maxStretch: 1.6)
        #expect(s.paw.distance(to: target) < 0.001)
        #expect(s.stretch == 1)
        #expect(abs(s.elbow.distance(to: shoulder) - 16) < 0.001)
        #expect(abs(s.elbow.distance(to: s.paw) - 17) < 0.001)
    }

    @Test func unreachableTargetStretchesUpToMax() {
        let far = CGPoint(x: 10, y: 130)
        let s = TwoBoneIK.solve(shoulder: shoulder, target: far, upper: 16, lower: 17, bendOutward: .left, maxStretch: 1.6)
        #expect(s.stretch <= 1.6 + 1e-9)
        #expect(abs(s.stretch - 1.6) < 1e-9)
        #expect(abs(s.paw.distance(to: shoulder) - 33 * 1.6) < 0.001)
        // paw lies on the shoulder→target line
        let dir = (far - shoulder).normalized, pdir = (s.paw - shoulder).normalized
        #expect(abs(dir.x - pdir.x) < 1e-6 && abs(dir.y - pdir.y) < 1e-6)

        let near = CGPoint(x: 60, y: 140) // just beyond reach, within stretch
        let s2 = TwoBoneIK.solve(shoulder: shoulder, target: near, upper: 16, lower: 17, bendOutward: .left, maxStretch: 1.6)
        #expect(s2.paw.distance(to: near) < 0.001)
        #expect(s2.stretch > 1 && s2.stretch < 1.6)
    }

    @Test func leftArmElbowBendsLeft() {
        let target = CGPoint(x: 80, y: 128)
        let s = TwoBoneIK.solve(shoulder: shoulder, target: target, upper: 16, lower: 17, bendOutward: .left, maxStretch: 1.6)
        #expect(s.elbow.x < (shoulder.x + s.paw.x) / 2)
    }

    @Test func rightArmElbowBendsRight() {
        let sh = CGPoint(x: 116, y: 104), target = CGPoint(x: 120, y: 128)
        let s = TwoBoneIK.solve(shoulder: sh, target: target, upper: 16, lower: 17, bendOutward: .right, maxStretch: 1.6)
        #expect(s.elbow.x > (sh.x + s.paw.x) / 2)
    }

    @Test func targetAtShoulderDoesNotProduceNaN() {
        let s = TwoBoneIK.solve(shoulder: shoulder, target: shoulder, upper: 16, lower: 17, bendOutward: .left, maxStretch: 1.6)
        #expect(!s.paw.x.isNaN && !s.paw.y.isNaN && !s.elbow.x.isNaN && !s.elbow.y.isNaN)
    }

    @Test func springConvergesWithoutOvershoot() {
        var spring = Spring(value: 0, target: 1, halfLife: 0.1)
        var last: CGFloat = 0
        for _ in 0..<60 { // 0.6 s at 100 Hz = 6 half-lives
            spring.step(0.01)
            #expect(spring.value >= last - 1e-12)
            #expect(spring.value <= 1 + 1e-9)
            last = spring.value
        }
        #expect(spring.value > 0.99)
    }

    @Test func springPointMovesBothAxes() {
        var p = SpringPoint(value: .zero, target: CGPoint(x: 10, y: -10), halfLife: 0.05)
        for _ in 0..<100 { p.step(0.01) }
        #expect(p.value.distance(to: CGPoint(x: 10, y: -10)) < 0.01)
    }

    @Test func tailTipLagsBase() {
        var tail = TailChain(segments: 7, length: 6)
        for _ in 0..<200 { tail.step(baseAngle: 0, curl: 0, dt: 0.01) }
        let before = tail.angles
        for _ in 0..<10 { tail.step(baseAngle: 1, curl: 0, dt: 0.01) } // 100 ms
        let baseMove = abs(tail.angles[0] - before[0]), tipMove = abs(tail.angles[6] - before[6])
        #expect(baseMove > tipMove)
        #expect(tail.points(from: .zero).count == 8)
    }
}
