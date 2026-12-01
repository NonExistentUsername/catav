import CoreGraphics
import Foundation
import Testing
@testable import CatKit

@Suite struct BacklightTests {
    private func facts(mode: Double = 0, brightness: Double = 0.6, reported: Double?? = .none) -> BrainFacts {
        var c = BrainConfig()
        c.modules[KeyboardBacklightModule.mode] = mode
        c.modules[KeyboardBacklightModule.brightness] = brightness
        var f = BrainFacts(config: c, start: 0)
        if case .some(let r) = reported { f[KeyboardBacklight.self].reported = r }
        return f
    }
    private func state(_ f: BrainFacts) -> Double? { KeyboardBacklightProp().state(f, at: 0) }

    @Test func syncFollowsTheMac() {
        #expect(state(facts(reported: .some(0.5))) == 0.5)
        #expect(state(facts(reported: .some(nil))) == nil)
        #expect(state(facts()) == nil)
    }

    @Test func offShowsNothing() {
        #expect(state(facts(mode: 1, reported: .some(0.5))) == nil)
    }

    @Test func customUsesTheSlider() {
        #expect(state(facts(mode: 2, brightness: 0.3)) == 0.3)
        #expect(state(facts(mode: 2, brightness: 0.3, reported: .some(0.9))) == 0.3)
    }

    @Test func theProjectionKeepsTheReportedLevel() {
        let cat = TestCat()
        cat.send(KeyboardBacklightChanged(level: 0.25), at: 0.5)
        cat.run(until: 1)
        #expect(cat.frames.last!.output.props.first { $0.id == .keyboardBacklight }?.fill == 0.25)
    }

    @MainActor @Test func lightingFollowsTheLevelSmoothly() {
        let d = KeyboardBacklightDrawing()
        func at(_ clock: TimeInterval, _ fill: Double) -> CGFloat {
            d.apply(PropPose(id: .keyboardBacklight, fill: fill, shown: 1, drop: 0, clock: clock))
            return d.lighting?.backlight ?? -1
        }
        for k in 0...10 { _ = at(Double(k) * 0.1, 0.2) }
        #expect(abs(at(1.0, 0.2) - KeyboardBacklightModule.shown(0.2)) < 0.01)
        let mid = at(1.1, 1)
        #expect(mid > KeyboardBacklightModule.shown(0.2) && mid < 0.99)
        var v: CGFloat = 0
        for k in 2...6 { v = at(1.0 + Double(k) * 0.1, 1) }
        #expect(v > 0.98)
    }

    @MainActor @Test func lightingFadesWithThePropsPopInAndLeave() {
        let d = KeyboardBacklightDrawing()
        d.apply(PropPose(id: .keyboardBacklight, fill: 1, shown: 0.5, drop: 0, clock: 0))
        #expect(abs((d.lighting?.backlight ?? 0) - 0.5) < 0.01)
        d.apply(PropPose(id: .keyboardBacklight, fill: 1, shown: 1, drop: 0, leaving: 1, clock: 0.1))
        #expect((d.lighting?.backlight ?? 1) < 0.01)
    }

    @Test func changesOnlyPastOnePercent() {
        let report = KeyboardBacklightModule.shouldReport
        #expect(report(.none, 0.5))          // the first reading
        #expect(report(.some(nil), 0.5))     // a backlight appears
        #expect(!report(.some(0.5), 0.505))
        #expect(report(.some(0.5), 0.52))
        #expect(report(.some(0.5), nil))     // it disappears
        #expect(!report(.some(nil), nil))
    }

    @Test func wantsReadingsOnlyForSync() {
        var s = ModuleSettings()
        #expect(KeyboardBacklightModule.wantsReadings(s))
        s[KeyboardBacklightModule.mode] = 2
        #expect(!KeyboardBacklightModule.wantsReadings(s))
        s[KeyboardBacklightModule.mode] = 0
        s.set(.keyboardBacklight, on: false)
        #expect(!KeyboardBacklightModule.wantsReadings(s))
    }
}
