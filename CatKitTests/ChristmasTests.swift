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
}
