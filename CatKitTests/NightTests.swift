import CoreGraphics
import Foundation
import Testing
@testable import CatKit

/// Night eyes: dark from sunset to sunrise where the Mac is, or where the person said.
@Suite struct NightTests {
    private func amsterdam(_ seconds: Double) -> LocalTime {
        LocalTime(month: 6, day: 21, secondsIntoDay: seconds, southern: false, utcOffset: 7200,
                  zoneLatitude: 52.37, zoneLongitude: 4.90, daylightSaving: true)
    }
    private func night(_ time: LocalTime, _ change: (inout BrainConfig) -> Void = { _ in }) -> Double {
        var c = BrainConfig()
        change(&c)
        let b = CatBrain(geometry: .make(.ansi), config: c, seed: 1, start: 0)
        b.receive(time, at: 0)
        _ = b.tick(at: 0.1)
        return b.facts[Night.self].amount
    }

    @Test func daylightIsZeroMidnightIsOne() {
        #expect(night(amsterdam(12 * 3600)) == 0)
        #expect(night(amsterdam(1 * 3600)) == 1)
    }

    @Test func theRampCentresOnSunset() {
        guard case let .normal(_, sunset) = Sun.day(month: 6, day: 21, utcOffset: 7200, latitude: 52.37, longitude: 4.90) else {
            Issue.record("no sunset"); return
        }
        #expect(abs(night(amsterdam(sunset)) - 0.5) <= 0.05)
    }

    @Test func aSetLocationWins() {
        // 18:00 in Amsterdam is still day there, but night in Sydney (dark from 08:54 to 23:00 Amsterdam time).
        #expect(night(amsterdam(18 * 3600)) == 0)
        let sydney = night(amsterdam(18 * 3600)) { c in
            c.modules[NightEyesModule.located] = true
            c.modules[NightEyesModule.latitude] = -33.87
            c.modules[NightEyesModule.longitude] = 151.21
        }
        #expect(sydney == 1)
    }

    @Test func alwaysIsNight() {
        #expect(night(amsterdam(12 * 3600)) { $0.modules[NightEyesModule.when] = 1 } == 1)
    }

    @MainActor @Test func rendererDimsButEyesAndLitKeysStay() {
        let r = CatRenderer(geometry: .make(.ansi), theme: .ink)
        let gold = RGBA(0xFFE7A3)
        r.setLighting(backlight: 0, keys: [.one: gold])
        let capBefore = r.keyFill(.a), litBefore = r.keyFill(.one)
        r.setNight(0.55)
        #expect(r.keyFill(.a) != capBefore)
        #expect(r.keyFill(.one) == litBefore)
        #expect(abs(r.eyeGlowOpacity - 1) < 0.01)
        #expect(abs(r.nightAmount - 0.55) < 0.02)
    }

    /// Clear forgets the place itself, not only the switch (it's stored with the settings).
    @Test func clearForgetsTheLocation() {
        let spec = NightEyesModule().settings.first { if case .location = $0.kind { true } else { false } }!
        var m = ModuleSettings()
        m[NightEyesModule.located] = true
        m[NightEyesModule.latitude] = 52.4
        m[NightEyesModule.longitude] = 4.9
        m.clearLocation(spec)
        #expect(!m[NightEyesModule.located])
        #expect(m[NightEyesModule.latitude] == 0)
        #expect(m[NightEyesModule.longitude] == 0)
    }
}
