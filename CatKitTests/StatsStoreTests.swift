import Foundation
import Testing
@testable import CatKit

@Suite struct StatsStoreTests {
    var cal: Calendar = {
        var c = Calendar(identifier: .gregorian)
        c.timeZone = TimeZone(identifier: "Europe/Kyiv")!
        return c
    }()

    func date(_ y: Int, _ m: Int, _ d: Int, _ h: Int = 12, _ mi: Int = 0, _ s: Int = 0) -> Date {
        cal.date(from: DateComponents(year: y, month: m, day: d, hour: h, minute: mi, second: s))!
    }

    func store() -> StatsStore { StatsStore(fileURL: nil, calendar: cal) }

    func addKeys(_ st: StatsStore, _ n: Int, on day: Date) {
        for i in 0..<n { st.recordKey(at: day.addingTimeInterval(Double(i) * 0.2), producesCharacter: true) }
    }

    @Test func countsKeysPerDay() {
        let st = store()
        addKeys(st, 42, on: date(2026, 12, 1))
        #expect(st.today(date(2026, 12, 1, 18)).keys == 42)
        #expect(st.today(date(2026, 12, 2)).keys == 0)
    }

    @Test func activeSecondsIgnoreGapsOverTwoSeconds() {
        let st = store()
        let d = date(2026, 12, 1)
        st.recordKey(at: d, producesCharacter: true)
        st.recordKey(at: d.addingTimeInterval(1), producesCharacter: true)
        st.recordKey(at: d.addingTimeInterval(30), producesCharacter: true)
        st.recordKey(at: d.addingTimeInterval(31.5), producesCharacter: true)
        #expect(abs(st.today(d).activeSeconds - 2.5) < 1e-9)
    }

    @Test func rollsOverAtLocalMidnight() {
        let st = store()
        st.recordKey(at: date(2026, 12, 1, 23, 59, 59), producesCharacter: true)
        st.recordKey(at: date(2026, 12, 2, 0, 0, 1), producesCharacter: true)
        #expect(st.today(date(2026, 12, 1)).keys == 1)
        #expect(st.today(date(2026, 12, 2)).keys == 1)
        #expect(st.today(date(2026, 12, 2)).activeSeconds == 0) // gap crosses days: not counted on the new day
    }

    @Test func streakCountsConsecutiveDaysOver500() {
        let st = store()
        for d in 1...4 { addKeys(st, 600, on: date(2026, 11, d)) }
        addKeys(st, 600, on: date(2026, 11, 6))
        #expect(st.streak(asOf: date(2026, 11, 6, 20)) == 1)
        #expect(st.streak(asOf: date(2026, 11, 4, 20)) == 4)
    }

    @Test func streakIncludesYesterdayWhenTodayBelowThreshold() {
        let st = store()
        for d in 1...3 { addKeys(st, 600, on: date(2026, 11, d)) }
        addKeys(st, 10, on: date(2026, 11, 4))
        #expect(st.streak(asOf: date(2026, 11, 4, 9)) == 3)
        #expect(st.streak(asOf: date(2026, 11, 6, 9)) == 0)
    }

    @Test func streakAcrossDSTChange() {
        let st = store()
        for d in 28...30 { addKeys(st, 600, on: date(2026, 3, d, 1)) }
        #expect(st.streak(asOf: date(2026, 3, 30, 23)) == 3)
    }

    @Test func weekIsSevenEntriesZeroFilled() {
        let st = store()
        addKeys(st, 5, on: date(2026, 12, 1))
        let w = st.week(endingOn: date(2026, 12, 3))
        #expect(w.count == 7)
        #expect(w.last?.day == "2026-12-03")
        #expect(w.first?.day == "2026-11-27")
        #expect(w.map(\.keys) == [0, 0, 0, 0, 5, 0, 0])
    }

    @Test func recapOnlyOnMonday() throws {
        let st = store()
        addKeys(st, 700, on: date(2026, 11, 24)) // Tue of the week before
        addKeys(st, 100, on: date(2026, 11, 18))
        st.recordWPM(64, at: date(2026, 11, 24))
        #expect(st.recap(for: date(2026, 12, 1)) == nil) // a Tuesday
        let r = try #require(st.recap(for: date(2026, 11, 30))) // Monday
        #expect(r.keys == 700)
        #expect(r.previousWeekKeys == 100)
        #expect(r.bestDay == "2026-11-24")
        #expect(r.averageWPM == 64)
    }

    @Test func wpmAverageAndPeak() {
        let st = store()
        st.recordWPM(50, at: date(2026, 12, 1))
        st.recordWPM(70, at: date(2026, 12, 1))
        #expect(st.today(date(2026, 12, 1)).averageWPM == 60)
        #expect(st.today(date(2026, 12, 1)).peakWPM == 70)
    }

    @Test func retains365Days() {
        let st = store()
        addKeys(st, 1, on: date(2025, 11, 1))
        addKeys(st, 1, on: date(2026, 12, 1))
        #expect(st.allDays.count == 1)
    }

    @Test func saveLoadRoundTrip() throws {
        let url = FileManager.default.temporaryDirectory.appendingPathComponent("catav-stats-\(UUID()).json")
        defer { try? FileManager.default.removeItem(at: url) }
        let a = StatsStore(fileURL: url, calendar: cal)
        addKeys(a, 12, on: date(2026, 12, 1))
        a.recordWPM(55, at: date(2026, 12, 1))
        try a.save()
        let b = StatsStore(fileURL: url, calendar: cal)
        try b.load()
        #expect(b.today(date(2026, 12, 1)) == a.today(date(2026, 12, 1)))
    }

    @Test func resetClearsEverything() {
        let st = store()
        addKeys(st, 12, on: date(2026, 12, 1))
        st.reset()
        #expect(st.allDays.isEmpty)
    }

    @Test func storesNoKeyIdentities() throws {
        let url = FileManager.default.temporaryDirectory.appendingPathComponent("catav-stats-\(UUID()).json")
        defer { try? FileManager.default.removeItem(at: url) }
        let st = StatsStore(fileURL: url, calendar: cal)
        addKeys(st, 3, on: date(2026, 12, 1))
        try st.save()
        let json = try JSONSerialization.jsonObject(with: Data(contentsOf: url)) as! [String: Any]
        #expect(Set(json.keys) == ["version", "days"])
        let day = (json["days"] as! [[String: Any]])[0]
        #expect(Set(day.keys) == ["day", "keys", "activeSeconds", "wpmSum", "wpmCount", "peakWPM"])
    }
}
