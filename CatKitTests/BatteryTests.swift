import Foundation
import Testing
@testable import CatKit

/// Battery: droops when low, flops when nearly empty, perks up when plugged in.
@Suite struct BatteryTests {
    private func cat() -> TestCat {
        var c = BrainConfig()
        c.sleepDelay = 900
        c.modules.set(.routines, on: false)
        return TestCat(config: c, fps: 10)
    }
    private func modes(_ c: TestCat, from: Double, to: Double) -> Set<Mode> {
        Set(c.frames.filter { $0.t >= from && $0.t <= to }.map(\.output.mode))
    }

    @Test func lowBatteryDroops() {
        let c = cat()
        c.send(BatteryChanged(level: 0.15, charging: false), at: 1)
        c.type("hello", from: 5, every: 0.2)
        c.run(until: 7)
        #expect(modes(c, from: 2, to: 4.5) == [.batteryLow])
        #expect(modes(c, from: 5.2, to: 5.8).contains(.typing))
    }

    @Test func nearlyEmptyFlopsWhileIdle() {
        let c = cat()
        c.send(BatteryChanged(level: 0.07, charging: false), at: 1)
        c.run(until: 4)
        #expect(modes(c, from: 2, to: 4) == [.batteryFlat])
    }

    @Test func pluggingInPerksUp() {
        let c = cat()
        c.send(BatteryChanged(level: 0.15, charging: false), at: 1)
        c.send(BatteryChanged(level: 0.15, charging: true), at: 3)
        c.run(until: 6)
        #expect(c.frames.filter { $0.output.gestures.contains(.perkUp) }.count == 1)
        func bolt(_ t: Double) -> Bool { c.frames.min { abs($0.t - t) < abs($1.t - t) }!.output.props.contains { $0.id == .chargingBolt } }
        #expect(bolt(4))
        #expect(!bolt(5.6))
        #expect(!modes(c, from: 3.5, to: 6).contains(.batteryLow))   // charging: no droop
    }

    @Test func noBatteryNoMood() {   // Review Focus 3
        let c = cat()
        c.send(BatteryChanged(level: nil, charging: true), at: 1)
        c.send(BatteryChanged(level: nil, charging: false), at: 2)
        c.run(until: 4)
        #expect(modes(c, from: 0, to: 4).isDisjoint(with: [.batteryLow, .batteryFlat]))
        #expect(c.frames.allSatisfy { !$0.output.gestures.contains(.perkUp) })
    }

    /// The first reading on the charger (the app launching, the feature turned on) is no plug-in.
    @Test func aFirstReadingOnTheChargerIsNoPlugIn() {
        let c = cat()
        c.send(BatteryChanged(level: 0.8, charging: true), at: 1)
        c.run(until: 4)
        #expect(c.frames.allSatisfy { !$0.output.gestures.contains(.perkUp) })
        #expect(c.frames.allSatisfy { !$0.output.props.contains { $0.id == .chargingBolt } })
    }
}
