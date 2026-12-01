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
