import Foundation
import Testing
import MacShell

@Suite struct LocalTimeTests {
    /// Final review: the app read the month from the Mac's own calendar (Persian, Islamic … gave wrong months).
    @Test func localTimeIsGregorian() {
        var components = DateComponents()
        components.year = 2026; components.month = 12; components.day = 15; components.hour = 12
        let date = Foundation.Calendar(identifier: .gregorian).date(from: components)!
        let t = LocalTime.make(at: date, timeZone: .current, region: "IR")
        #expect(t.month == 12 && t.day == 15 && !t.southern)
    }
}
