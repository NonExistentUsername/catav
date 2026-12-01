import CoreGraphics
import Foundation
import Testing
@testable import CatKit

@Suite struct TeaTests {
    private func cup(_ f: TestCat.Frame) -> PropID? {
        f.output.props.first { $0.id == .teaMug || $0.id == .popcornBucket }?.id
    }
    private func frame(_ cat: TestCat, at t: TimeInterval) -> TestCat.Frame { cat.frames.min { abs($0.t - t) < abs($1.t - t) }! }
    private func config(snack: Double) -> BrainConfig {
        var c = BrainConfig()
        c.modules[PopcornModule.snack] = snack
        return c
    }
    private func watching(snack: Double, month: Int, day: Int, fps: Double = 10) -> TestCat {
        let cat = TestCat(config: config(snack: snack), fps: fps)
        cat.send(LocalTime(month: month, day: day, secondsIntoDay: 43200, southern: false), at: 0)
        cat.send(VideoPlayingChanged(on: true), at: 0.1)
        return cat
    }

    @Test func autoMeansTeaInWinter() {
        let winter = watching(snack: 0, month: 12, day: 15); winter.run(until: 5)
        #expect(cup(frame(winter, at: 4.5)) == .teaMug)
        let summer = watching(snack: 0, month: 7, day: 10); summer.run(until: 5)
        #expect(cup(frame(summer, at: 4.5)) == .popcornBucket)
        let popcorn = watching(snack: 1, month: 12, day: 15); popcorn.run(until: 5)
        #expect(cup(frame(popcorn, at: 4.5)) == .popcornBucket)
        let tea = watching(snack: 2, month: 7, day: 10); tea.run(until: 5)
        #expect(cup(frame(tea, at: 4.5)) == .teaMug)
    }

    @Test func teaKeepsPopcornsPace() {
        let cat = watching(snack: 2, month: 7, day: 10)
        cat.run(until: 340)
        let snacks = cat.frames.compactMap { f in f.output.startedActivity.map { (t: f.t, a: $0) } }
        #expect(snacks.first?.a == .sipTea)
        #expect(abs((snacks.first?.t ?? 0) - 30.1) < 0.15)
        #expect(snacks.count > 16)
        let firstFifteen: [Activity] = snacks.prefix(15).map(\.a)
        #expect(firstFifteen.allSatisfy { $0 == .sipTea })
        #expect(snacks[15].a == .refillTea)
        let mug = { (t: TimeInterval) in self.frame(cat, at: t).output.props.first { $0.id == .teaMug }?.fill }
        #expect(mug(29.9) == 1)
        #expect(abs((mug(snacks[0].t + 0.1) ?? 0) - 14.0 / 15) < 1e-9)
    }

    @Test func snackIsFixedForTheSession() {   // Review Focus 2
        let cat = watching(snack: 0, month: 12, day: 15)
        cat.send(LocalTime(month: 3, day: 1, secondsIntoDay: 0, southern: false), at: 10)
        cat.set(config(snack: 1), at: 12)
        cat.send(VideoPlayingChanged(on: false), at: 25)
        cat.send(VideoPlayingChanged(on: true), at: 50)
        cat.run(until: 55)
        #expect(cup(frame(cat, at: 20)) == .teaMug)
        #expect(cup(frame(cat, at: 54)) == .popcornBucket)
    }

    @Test func unknownDateMeansPopcorn() {   // Review Focus 1
        let cat = TestCat(fps: 10)
        cat.send(VideoPlayingChanged(on: true), at: 0.1)
        cat.run(until: 5)
        #expect(cup(frame(cat, at: 4.5)) == .popcornBucket)
    }
}

@Suite struct TeaMotionTests {
    private func mug(_ f: TestCat.Frame) -> PropPose? { f.pose.props.first { $0.id == .teaMug } }
    private func teaCat() -> TestCat {
        var c = BrainConfig()
        c.modules[PopcornModule.snack] = 2
        let cat = TestCat(config: c, fps: 30)
        cat.send(VideoPlayingChanged(on: true), at: 0)
        return cat
    }

    @Test func mugIsHeldDuringASip() {
        let cat = teaCat()
        cat.run(until: 33)
        let start = cat.frames.first { $0.output.startedActivity == .sipTea }!.t
        let during = cat.frames.filter { $0.t > start + 0.5 && $0.t < start + 1.35 }
        #expect(!during.isEmpty && during.allSatisfy { mug($0)?.holding == true })
        #expect(cat.frames.filter { $0.t > start + 1.55 && $0.t < start + 1.8 }.allSatisfy { mug($0)?.holding == false })
    }

    @Test func aSipCutShortPutsTheMugDown() {   // Review Focus 4
        let probe = teaCat()
        probe.run(until: 31)
        let start = probe.frames.first { $0.output.startedActivity == .sipTea }!.t
        let cat = teaCat()
        cat.press(.k, at: start + 0.8)
        cat.run(until: start + 2)
        #expect(cat.frames.filter { $0.t > start + 0.9 }.allSatisfy { mug($0)?.holding != true })
    }

    @MainActor @Test func steamDrifts() {
        let d = TeaMugDrawing(layout: .standard)
        d.apply(PropPose(id: .teaMug, fill: 1, shown: 1, drop: 0, clock: 0))
        let before = d.wisps.first?.path
        d.apply(PropPose(id: .teaMug, fill: 1, shown: 1, drop: 0, clock: 1.3))
        #expect(before != nil && d.wisps.first?.path != before)
    }
}
