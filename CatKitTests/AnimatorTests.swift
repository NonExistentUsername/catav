import CoreGraphics
import Foundation
import Testing
@testable import CatKit

@Suite struct AnimatorTests {
    let geometry = KeyboardGeometry.make(.ansi)
    let layout = CatLayout.standard
    let dt = 1.0 / 120

    func output(_ mood: CatMood, commands: [PawCommand] = [], reactions: [Reaction] = [],
                action: IdleAction? = nil, gaze: Gaze = .none) -> BrainOutput {
        BrainOutput(mood: mood, startedAction: action, reactions: reactions, pawCommands: commands,
                    gaze: gaze, inZone: false, purring: mood == .petting)
    }

    func qTarget() -> CGPoint {
        let cap = geometry.cap(for: .q)!
        return CGPoint(x: cap.rect.midX, y: cap.rect.minY + 0.25)
    }

    @Test func pawReachesKeyWithin90ms() {
        var a = CatAnimator(layout: layout, geometry: geometry)
        for i in 0..<60 { _ = a.step(output(.idle), dt: dt, now: Double(i) * dt) } // settle
        let t0 = 0.5
        var landed = 0
        var pose = a.step(output(.typing, commands: [.press(.left, target: qTarget(), hold: false, isReturn: false, code: .q)]), dt: dt, now: t0)
        landed += a.landedKeys.filter { $0 == .q }.count
        var t = t0
        while t < t0 + 0.09 - 1e-9 {
            t += dt
            pose = a.step(output(.typing), dt: dt, now: t)
            landed += a.landedKeys.filter { $0 == .q }.count
        }
        let goal = layout.canvasPoint(keyboardPoint: qTarget(), geometry: geometry)
        #expect(pose.pawL.target.distance(to: goal) < 1)
        #expect(landed == 1)
    }

    @Test func retargetMidFlightStartsFromCurrentPosition() {
        var a = CatAnimator(layout: layout, geometry: geometry)
        for i in 0..<60 { _ = a.step(output(.idle), dt: dt, now: Double(i) * dt) }
        let aCap = geometry.cap(for: .a)!
        let aTarget = CGPoint(x: aCap.rect.midX, y: aCap.rect.minY + 0.25)
        var t = 0.5
        var last = a.step(output(.typing, commands: [.press(.left, target: qTarget(), hold: false, isReturn: false, code: .q)]), dt: dt, now: t).pawL.target
        for _ in 0..<4 { t += dt; last = a.step(output(.typing), dt: dt, now: t).pawL.target }
        t += dt
        let after = a.step(output(.typing, commands: [.press(.left, target: aTarget, hold: false, isReturn: false, code: .a)]), dt: dt, now: t).pawL.target
        #expect(after.distance(to: last) < 6)
    }

    @Test func keyStaysVisiblyDownAtLeast50ms() {
        var a = CatAnimator(layout: layout, geometry: geometry)
        var t = 0.0
        _ = a.step(output(.typing, commands: [
            .press(.left, target: qTarget(), hold: false, isReturn: false, code: .q),
            .release(.left, code: .q),
        ]), dt: dt, now: t)
        var downFrames: [Double] = []
        for _ in 0..<60 {
            t += dt
            _ = a.step(output(.typing), dt: dt, now: t)
            if a.pressedKeys.contains(.q) { downFrames.append(t) }
        }
        let span = (downFrames.last ?? 0) - (downFrames.first ?? 0)
        #expect(span >= 0.05 - dt)
        #expect(!a.pressedKeys.contains(.q))
    }

    @Test func heldModifierStaysDownUntilRelease() {
        var a = CatAnimator(layout: layout, geometry: geometry)
        var t = 0.0
        let cmd = geometry.cap(for: .command)!
        let target = CGPoint(x: cmd.rect.midX, y: cmd.rect.minY + 0.25)
        _ = a.step(output(.typing, commands: [.press(.left, target: target, hold: true, isReturn: false, code: .command)]), dt: dt, now: t)
        for _ in 0..<120 { t += dt; _ = a.step(output(.typing), dt: dt, now: t) }
        #expect(a.pressedKeys.contains(.command))
        _ = a.step(output(.typing, commands: [.release(.left, code: .command)]), dt: dt, now: t + dt)
        _ = a.step(output(.typing), dt: dt, now: t + 0.1)
        #expect(!a.pressedKeys.contains(.command))
    }

    @Test func asleepPoseHasClosedEyesAndZzz() {
        var a = CatAnimator(layout: layout, geometry: geometry)
        var pose = Pose.sitting
        var t = 0.0
        for _ in 0..<240 { t += dt; pose = a.step(output(.asleep), dt: dt, now: t) }
        #expect(pose.eyeOpen < 0.05)
        #expect(pose.zzz)
    }

    @Test func coveringPutsPawsOverEyes() {
        var a = CatAnimator(layout: layout, geometry: geometry)
        var pose = Pose.sitting
        var t = 0.0
        for _ in 0..<180 { t += dt; pose = a.step(output(.coveringEyes), dt: dt, now: t) }
        let eyeL = layout.eyeL + pose.headOffset, eyeR = layout.eyeR + pose.headOffset
        #expect(pose.pawL.target.distance(to: eyeL) < 8)
        #expect(pose.pawR.target.distance(to: eyeR) < 8)
    }

    @Test func reduceMotionHalvesBreathing() {
        func maxBreath(_ reduce: Bool) -> CGFloat {
            var a = CatAnimator(layout: layout, geometry: geometry)
            a.reduceMotion = reduce
            var m: CGFloat = 0, t = 0.0
            for _ in 0..<(120 * 6) { t += dt; m = max(m, abs(a.step(output(.idle), dt: dt, now: t).breath)) }
            return m
        }
        #expect(maxBreath(true) / maxBreath(false) <= 0.55)
    }

    @Test func poseBlendIsLinear() {
        var a = Pose.sitting, b = Pose.sitting
        a.eyeOpen = 0; b.eyeOpen = 1
        a.headOffset = CGVector(dx: 0, dy: 0); b.headOffset = CGVector(dx: 4, dy: -2)
        let m = Pose.lerp(a, b, 0.5)
        #expect(abs(m.eyeOpen - 0.5) < 1e-9)
        #expect(abs(m.headOffset.dx - 2) < 1e-9 && abs(m.headOffset.dy + 1) < 1e-9)
    }

    @Test func clipsHaveMonotonicKeys() {
        for id in ClipID.all {
            let clip = Clip.make(id)
            #expect(!clip.keys.isEmpty)
            for i in 1..<clip.keys.count { #expect(clip.keys[i].t > clip.keys[i - 1].t) }
            #expect(clip.keys.first!.t >= 0)
            #expect(clip.keys.last!.t <= clip.duration + 1e-9)
        }
    }

    @Test func idleActionClipChangesPose() {
        var a = CatAnimator(layout: layout, geometry: geometry)
        var t = 0.0
        _ = a.step(output(.idle, action: .yawn), dt: dt, now: t)
        var maxMouth: CGFloat = 0
        for _ in 0..<(120 * 3) { t += dt; maxMouth = max(maxMouth, a.step(output(.idle), dt: dt, now: t).mouthOpen) }
        #expect(maxMouth > 0.8)
    }

    @Test func pawPositionsAreReachable() {
        // Even the far bottom-left key must never produce a NaN or an arm longer than max stretch.
        var a = CatAnimator(layout: layout, geometry: geometry)
        let fn = geometry.cap(for: .function)!
        var t = 0.0
        var pose = a.step(output(.typing, commands: [.press(.left, target: CGPoint(x: fn.rect.midX, y: fn.rect.midY), hold: false, isReturn: false, code: .function)]), dt: dt, now: t)
        for _ in 0..<30 { t += dt; pose = a.step(output(.typing), dt: dt, now: t) }
        let reach = layout.foreleg.maxReach
        #expect(!pose.pawL.target.x.isNaN)
        #expect(pose.pawL.target.distance(to: pose.pawL.shoulder) <= reach + 0.01)
    }

    @Test func pawLiftsCurledBetweenTapsAndLandsFlat() {
        var a = CatAnimator(layout: layout, geometry: geometry); var t = 0.0
        func run(_ o: BrainOutput, until end: Double) -> Pose {
            var p = a.pose; while t < end - 1e-9 { t += dt; p = a.step(o, dt: dt, now: t) }; return p
        }
        _ = run(output(.idle), until: 0.5)
        t += dt; _ = a.step(output(.typing, commands: [.press(.left, target: qTarget(), hold: false, isReturn: false, code: .q)]), dt: dt, now: t)
        var p = run(output(.typing), until: t + 0.09)
        #expect(p.pawL.state == .flat && p.pawL.press > 0.5)     // just landed: flat, pressing
        p = run(output(.typing), until: t + 0.25)
        #expect(p.pawL.state == .curled && p.pawL.lift > 0.5)    // hovering between taps
        p = run(output(.idle), until: t + 1.5)
        #expect(p.pawL.state == .flat && p.pawL.lift < 0.05)     // typing stopped: settles
    }

    @Test func moodsAndClipsSetPawStates() {
        func settle(_ o: BrainOutput, _ secs: Double) -> Pose {
            var a = CatAnimator(layout: layout, geometry: geometry); var p = a.pose; var t = 0.0
            while t < secs { t += dt; p = a.step(o, dt: dt, now: t) }; return p
        }
        func play(_ action: IdleAction, sampleAt s: Double) -> Pose {
            var a = CatAnimator(layout: layout, geometry: geometry)
            var p = a.step(output(.idle, action: action), dt: dt, now: dt); var t = dt
            while t < s { t += dt; p = a.step(output(.idle), dt: dt, now: t) }; return p
        }
        let cover = settle(output(.coveringEyes), 1)
        #expect(cover.pawL.state == .pads && cover.pawR.state == .pads)
        let dragged = settle(output(.dragged), 1)
        #expect(dragged.pawL.state == .curled && dragged.pawR.state == .curled)
        #expect(settle(output(.asleep), 3).sleepBlend > 0.9)
        #expect(play(.wave, sampleAt: 0.4).pawR.state == .pads)
        #expect(play(.groom, sampleAt: 1.0).pawR.state == .groom)
        #expect(play(.yawn, sampleAt: 1.3).yawn > 0.8)            // yawn clip is wide from 1.0 to 1.6 s
    }
}
