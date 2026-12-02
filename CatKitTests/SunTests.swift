import Foundation
import Testing
@testable import CatKit

/// Sunrise and sunset from the date and a place (NOAA), and the time zone's own city.
@Suite struct SunTests {
    private func hm(_ seconds: Double) -> Double { seconds / 3600 }

    @Test func amsterdamMidsummer() {
        guard case let .normal(sunrise, sunset) = Sun.day(month: 6, day: 21, utcOffset: 7200, latitude: 52.37, longitude: 4.90) else {
            Issue.record("expected a normal day"); return
        }
        #expect(abs(sunset - (22 * 3600 + 6 * 60)) <= 180)
        #expect(abs(sunrise - (5 * 3600 + 18 * 60)) <= 180)
    }

    @Test func sydneyMidwinter() {
        guard case let .normal(_, sunset) = Sun.day(month: 6, day: 21, utcOffset: 36000, latitude: -33.87, longitude: 151.21) else {
            Issue.record("expected a normal day"); return
        }
        #expect(abs(sunset - (16 * 3600 + 54 * 60)) <= 180)
    }

    @Test func polarDayAndNight() {   // Review Focus 2
        #expect(Sun.day(month: 6, day: 21, utcOffset: 7200, latitude: 69.65, longitude: 18.96) == .polarDay)
        #expect(Sun.day(month: 12, day: 21, utcOffset: 3600, latitude: 69.65, longitude: 18.96) == .polarNight)
    }

    @Test func zoneCoordinates() {
        let ams = ZoneCoordinates.lookup("Europe/Amsterdam")
        #expect(ams.map { abs($0.latitude - 52.37) < 0.05 && abs($0.longitude - 4.90) < 0.05 } ?? false)
        let syd = ZoneCoordinates.lookup("Australia/Sydney")
        #expect(syd.map { abs($0.latitude + 33.87) < 0.05 && abs($0.longitude - 151.22) < 0.05 } ?? false)
        #expect(ZoneCoordinates.lookup("Nowhere/Atlantis") == nil)
    }
}
