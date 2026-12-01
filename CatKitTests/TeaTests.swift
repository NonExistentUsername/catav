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
        // "grab" at 0.58 s, "down" at 1.88 s (markers arrive a frame late).
        let during = cat.frames.filter { $0.t > start + 0.7 && $0.t < start + 1.8 }
        #expect(!during.isEmpty && during.allSatisfy { mug($0)?.holding == true })
        #expect(cat.frames.filter { $0.t > start + 1.98 && $0.t < start + 2.1 }.allSatisfy { mug($0)?.holding == false })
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

@Suite struct TeaReviewFixTests {
    private func mug(_ f: TestCat.Frame) -> PropPose? { f.pose.props.first { $0.id == .teaMug } }
    private func teaCat(fps: Double = 60) -> TestCat {
        var c = BrainConfig()
        c.modules[PopcornModule.snack] = 2
        let cat = TestCat(config: c, fps: fps)
        cat.send(VideoPlayingChanged(on: true), at: 0)
        return cat
    }
    /// Where the mug is drawn: on the desk, or carried by the paw from its grip point.
    private func mugCenter(_ f: TestCat.Frame) -> CGPoint {
        let rest = CGPoint(x: TeaMugDrawing.cx, y: 100)
        guard mug(f)?.holding == true else { return rest }
        let paw = f.pose.pawL.target
        return CGPoint(x: rest.x + paw.x - TeaMugDrawing.grip.x, y: rest.y + paw.y - TeaMugDrawing.grip.y)
    }

    /// Final review: the mug hopped ~5 units when taken and ~16 when set down (the paw lags its target).
    @Test func mugDoesNotJumpWhenTakenOrSetDown() {
        let cat = teaCat()
        cat.run(until: 33)
        var worst: CGFloat = 0
        for (a, b) in zip(cat.frames, cat.frames.dropFirst()) where mug(a)?.holding != mug(b)?.holding {
            let pa = mugCenter(a), pb = mugCenter(b)
            worst = max(worst, hypot(pb.x - pa.x, pb.y - pa.y))
        }
        #expect(worst < 1.5)
    }

    /// Final review: a session ending (or popcorn switched off) mid-sip left the mug riding the paw, then vanishing.
    @Test func aLeavingMugIsNeverHeld() {
        let probe = teaCat(fps: 30)
        probe.run(until: 31)
        let start = probe.frames.first { $0.output.startedActivity == .sipTea }!.t
        let cat = teaCat(fps: 30)
        var off = BrainConfig()
        off.modules[PopcornModule.snack] = 2
        off.modules.set(.popcorn, on: false)
        cat.set(off, at: start + 0.8)
        cat.run(until: start + 2)
        #expect(!cat.frames.contains { (mug($0)?.leaving ?? 0) > 0 && mug($0)?.holding == true })
    }

    /// Final review: the app read the month from the Mac's own calendar (Persian, Islamic … gave wrong months).
    @Test func localTimeIsGregorian() {
        var components = DateComponents()
        components.year = 2026; components.month = 12; components.day = 15; components.hour = 12
        let date = Foundation.Calendar(identifier: .gregorian).date(from: components)!
        let t = LocalTime.make(at: date, timeZone: .current, region: "IR")
        #expect(t.month == 12 && t.day == 15 && !t.southern)
    }
}
