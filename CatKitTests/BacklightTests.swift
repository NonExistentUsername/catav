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
        for k in 0...30 { _ = at(Double(k) * 0.1, 0.2) }
        #expect(abs(at(3.0, 0.2) - KeyboardBacklightModule.shown(0.2)) < 0.01)
        let mid = at(3.1, 1)
        _ = at(3.2, 1)
        let later = at(3.3, 1)
        #expect(mid > KeyboardBacklightModule.shown(0.2))
        #expect(later < 0.8)   // a once-a-second reading fades over most of that second, not in a step
        var v: CGFloat = 0
        for k in 2...20 { v = at(3.0 + Double(k) * 0.1, 1) }
        #expect(v > 0.98)
    }

    @MainActor @Test func lightingSettlesAtZero() {   // energy: no near-zero glow left drawing for minutes
        let d = KeyboardBacklightDrawing()
        d.apply(PropPose(id: .keyboardBacklight, fill: 0.6, shown: 1, drop: 0, clock: 0))
        for k in 1...60 { d.apply(PropPose(id: .keyboardBacklight, fill: 0.0001, shown: 1, drop: 0, clock: Double(k) * 0.1)) }
        #expect(d.lighting?.backlight == KeyboardBacklightModule.shown(0.0001))
    }

    @Test func aDarkMacBacklightIsNoProp() {   // energy: Sync in daylight shows (and costs) nothing
        #expect(state(facts(reported: .some(0))) == nil)
        #expect(state(facts(reported: .some(0.0005))) == nil)
    }

    @Test func leavingSyncForgetsTheMacsLevel() {   // no flash of an old level when Sync comes back
        var sync = BrainConfig(), off = BrainConfig()
        off.modules[KeyboardBacklightModule.mode] = 1
        sync.modules[KeyboardBacklightModule.mode] = 0
        let cat = TestCat()
        cat.send(KeyboardBacklightChanged(level: 0.8), at: 0.5)
        cat.set(off, at: 1)
        cat.set(sync, at: 2)
        cat.run(until: 2.3)
        let f = cat.frames.min { abs($0.t - 2.2) < abs($1.t - 2.2) }!
        #expect(!f.output.props.contains { $0.id == .keyboardBacklight })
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
