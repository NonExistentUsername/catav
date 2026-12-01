import CoreGraphics
import Foundation
import QuartzCore
import Testing
@testable import CatKit

@Suite struct ChristmasTests {
    private func has(_ f: TestCat.Frame, _ id: PropID) -> Bool { f.output.props.contains { $0.id == id } }
    private func frame(_ cat: TestCat, at t: TimeInterval) -> TestCat.Frame { cat.frames.min { abs($0.t - t) < abs($1.t - t) }! }
    private func config(when: Double = 0, hat: Bool = true, snow: Bool = true, on: Bool = true) -> BrainConfig {
        var c = BrainConfig()
        c.modules[ChristmasModule.when] = when
        c.modules[ChristmasModule.hat] = hat
        c.modules[ChristmasModule.snow] = snow
        c.modules.set(.christmas, on: on)
        return c
    }
    private func cat(_ c: BrainConfig = BrainConfig(), month: Int? = 12, day: Int = 24, fps: Double = 10) -> TestCat {
        let cat = TestCat(config: c, fps: fps)
        if let month { cat.send(LocalTime(month: month, day: day, secondsIntoDay: 43200, southern: false), at: 0) }
        return cat
    }

    @Test func windowAndSwitchesShowAndHide() {   // Review Focus 1
        let eve = cat(); eve.run(until: 1)
        #expect(has(frame(eve, at: 0.5), .santaHat) && has(frame(eve, at: 0.5), .fallingSnow) && has(frame(eve, at: 0.5), .settledSnow))
        let after = cat(day: 27); after.run(until: 1)
        #expect(!has(frame(after, at: 0.5), .santaHat) && !has(frame(after, at: 0.5), .fallingSnow))
        let noSnow = cat(config(snow: false)); noSnow.run(until: 1)
        #expect(has(frame(noSnow, at: 0.5), .santaHat) && !has(frame(noSnow, at: 0.5), .fallingSnow))
        let noHat = cat(config(hat: false)); noHat.run(until: 1)
        #expect(!has(frame(noHat, at: 0.5), .santaHat) && has(frame(noHat, at: 0.5), .fallingSnow))
        let toggled = cat()
        toggled.set(config(on: false), at: 1)
        toggled.set(config(on: true), at: 2)
        toggled.run(until: 2.5)
        #expect(!has(frame(toggled, at: 1.5), .santaHat))
        #expect(has(frame(toggled, at: 2.3), .santaHat))
    }

    @Test func seasonChoices() {
        let dec5 = cat(month: 12, day: 5); dec5.run(until: 1)
        #expect(!has(frame(dec5, at: 0.5), .santaHat))
        let season = cat(config(when: 1), month: 12, day: 5); season.run(until: 1)
        #expect(has(frame(season, at: 0.5), .santaHat))
        let july = cat(config(when: 2), month: 7, day: 4); july.run(until: 1)
        #expect(has(frame(july, at: 0.5), .santaHat))
    }

    @Test func alwaysNeedsNoDate() {   // Review Focus 2
        let always = cat(config(when: 2), month: nil); always.run(until: 1)
        #expect(has(frame(always, at: 0.5), .santaHat))
        let around = cat(month: nil); around.run(until: 1)
        #expect(!has(frame(around, at: 0.5), .santaHat))
    }

    @Test func earSnowBuildsAndResets() {
        let c = cat(config(when: 2), month: nil, fps: 5)
        c.run(until: 610)
        let fill = { (t: TimeInterval) in self.frame(c, at: t).output.props.first { $0.id == .settledSnow }?.fill ?? -1 }
        #expect(abs(fill(300) - 0.5) < 0.01)
        #expect(fill(590) > 0.97)
        #expect(fill(605) < 0.05)
    }

    @MainActor @Test func hatDrawsOverHeadphones() {   // Review Focus 5
        let r = CatRenderer(geometry: .make(.ansi), theme: .ink)
        var pose = Pose()
        pose.props = [PropPose(id: .headphones, fill: 1, shown: 1, drop: 0), PropPose(id: .santaHat, fill: 1, shown: 1, drop: 0)]
        r.apply(pose)
        let phones = r.propDrawing(.headphones)!.parts[0].layer, hat = r.propDrawing(.santaHat)!.parts[0].layer
        let container = hat.superlayer!
        #expect(phones.superlayer === container)
        let order = container.sublayers!
        #expect(order.firstIndex { $0 === hat }! > order.firstIndex { $0 === phones }!)
    }

    @MainActor @Test func hatStaysOverHeadphonesPutOnLater() {   // the common order: hat first, AirPods later
        let r = CatRenderer(geometry: .make(.ansi), theme: .ink)
        var pose = Pose()
        pose.props = [PropPose(id: .santaHat, fill: 1, shown: 1, drop: 0)]
        r.apply(pose)
        pose.props = [PropPose(id: .headphones, fill: 1, shown: 1, drop: 0), PropPose(id: .santaHat, fill: 1, shown: 1, drop: 0)]
        r.apply(pose)
        let phones = r.propDrawing(.headphones)!.parts[0].layer, hat = r.propDrawing(.santaHat)!.parts[0].layer
        let order = hat.superlayer!.sublayers!
        let hatIndex = order.firstIndex { $0 === hat }!, phonesIndex = order.firstIndex { $0 === phones }!
        #expect(hatIndex > phonesIndex)
    }
}

@Suite struct ChristmasMotionTests {
    @MainActor @Test func snowFalls() {
        let d = FallingSnowDrawing(layout: .standard)
        d.apply(PropPose(id: .fallingSnow, fill: 1, shown: 1, drop: 0, clock: 0))
        let before = d.farFlakes.path
        d.apply(PropPose(id: .fallingSnow, fill: 1, shown: 1, drop: 0, clock: 1))
        #expect(before != nil && d.farFlakes.path != before)
    }

    @MainActor @Test func settledSnowGrows() {
        let d = SettledSnowDrawing(layout: .standard)
        d.apply(PropPose(id: .settledSnow, fill: 0.2, shown: 1, drop: 0, clock: 0))
        d.apply(PropPose(id: .settledSnow, fill: 0.2, shown: 1, drop: 0, clock: 120))
        let early = d.drift.path?.boundingBoxOfPath.height ?? 0
        d.apply(PropPose(id: .settledSnow, fill: 0.2, shown: 1, drop: 0, clock: 1200))
        let full = d.drift.path?.boundingBoxOfPath.height ?? 0
        #expect(early < full)
    }

    /// Two identical cats, one with snow: any head tilt difference is the shake-off.
    private func tiltDifference(typing: Bool, typeFrom: TimeInterval = 595, groomAt: TimeInterval? = nil) -> [(t: TimeInterval, d: CGFloat)] {
        func cat(snow: Bool) -> TestCat {
            var c = BrainConfig()
            c.sleepDelay = 900
            c.modules[ChristmasModule.when] = 2
            c.modules[ChristmasModule.snow] = snow
            let cat = TestCat(config: c, fps: 10)
            if typing { cat.type("merry christmas and a happy new year", from: typeFrom, every: 0.25) }
            if let groomAt { cat.play(.groom, at: groomAt) }
            cat.run(until: 602)
            return cat
        }
        let a = cat(snow: true), b = cat(snow: false)
        return zip(a.frames, b.frames).map { ($0.t, $0.pose.headTilt - $1.pose.headTilt) }
    }

    @Test func shakeOffOnlyWhenResting() {   // Review Focus 4
        let resting = tiltDifference(typing: false).filter { $0.t >= 600 && $0.t <= 600.7 }
        #expect(resting.contains { abs($0.d) > 0.08 })
        let typing = tiltDifference(typing: true).filter { $0.t >= 600 && $0.t <= 601 }
        #expect(typing.allSatisfy { abs($0.d) < 0.03 })
    }

    @Test func typingStopsAShakeAlreadyRunning() {
        let d = tiltDifference(typing: true, typeFrom: 600.1).filter { $0.t >= 600.3 && $0.t <= 601 }
        #expect(d.allSatisfy { abs($0.d) < 0.01 })
    }

    @Test func noShakeOverAnotherClip() {   // grooming at the reset: the snow just slides off
        let d = tiltDifference(typing: false, groomAt: 599).filter { $0.t >= 600 && $0.t <= 600.7 }
        #expect(d.allSatisfy { abs($0.d) < 0.01 })
    }

    @Test func capsShrinkDuringTheShake() {
        var c = BrainConfig()
        c.sleepDelay = 900
        c.modules[ChristmasModule.when] = 2
        let cat = TestCat(config: c, fps: 20)
        cat.run(until: 601.5)
        let fill = { (t: TimeInterval) in cat.frames.min { abs($0.t - t) < abs($1.t - t) }!.pose.props.first { $0.id == .settledSnow }?.fill ?? -1 }
        #expect(fill(600.1) > 0.5)                       // still mostly there as the head starts to shake
        #expect(fill(600.25) < fill(600.1))              // shrinking with it
        #expect(fill(600.8) < 0.01)                      // gone once the shake is over
    }

    @MainActor @Test func nearFlakesNeverReachTheKeyboard() {   // they'd blink out on the bezel
        let d = FallingSnowDrawing(layout: .standard)
        for k in 0..<300 {
            d.apply(PropPose(id: .fallingSnow, fill: 1, shown: 1, drop: 0, clock: Double(k) * 0.37))
            #expect((d.nearFlakes.path?.boundingBoxOfPath.maxY ?? 0) < 108.6)
        }
    }

    @MainActor @Test func settledSnowFadesInWithTheOthers() {
        let d = SettledSnowDrawing(layout: .standard)
        d.apply(PropPose(id: .settledSnow, fill: 0.5, shown: 0.3, drop: 0, clock: 0))
        #expect(d.parts.allSatisfy { abs($0.layer.opacity - 0.3) < 0.01 })
    }
}
