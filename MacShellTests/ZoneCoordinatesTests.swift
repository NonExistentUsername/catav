import Testing
import MacShell

@Suite struct ZoneCoordinatesTests {
    @Test func zoneCoordinates() {
        let ams = ZoneCoordinates.lookup("Europe/Amsterdam")
        #expect(ams.map { abs($0.latitude - 52.37) < 0.05 && abs($0.longitude - 4.90) < 0.05 } ?? false)
        let syd = ZoneCoordinates.lookup("Australia/Sydney")
        #expect(syd.map { abs($0.latitude + 33.87) < 0.05 && abs($0.longitude - 151.22) < 0.05 } ?? false)
        #expect(ZoneCoordinates.lookup("Nowhere/Atlantis") == nil)
    }
}
