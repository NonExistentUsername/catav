import Foundation
import Testing
@testable import CatKit

@Suite struct CalendarTests {
    private func day(_ month: Int, _ day: Int, at seconds: Double = 43200, south: Bool = false) -> CalendarDay {
        var f = BrainFacts(config: BrainConfig(), start: 0)
        var p = CalendarProjection()
        p.receive(LocalTime(month: month, day: day, secondsIntoDay: seconds, southern: south), &f, at: 0)
        return f[CalendarDay.self]
    }

    @Test func calendarRunsBetweenReports() {
        var facts = BrainFacts(config: BrainConfig(), start: 0)
        var p = CalendarProjection()
        p.receive(LocalTime(month: 12, day: 31, secondsIntoDay: 43200, southern: false), &facts, at: 10)
        let day = facts[CalendarDay.self]
        #expect(day.reportedAt == 10)
        #expect(abs(day.secondsIntoDay(at: 10.4) - 43200.4) < 1e-9)
        #expect(abs(day.secondsIntoDay(at: 10) - 43200) < 1e-9)
    }

    @Test func unknownDateIsNotASeason() {   // Review Focus 1
        let d = CalendarDay.initial
        #expect(!d.isWinter)
        #expect(!d.within(from: (12, 1), through: (1, 15)))
        #expect(d.secondsUntilMidnightEnding(month: 12, day: 31) == nil)
    }

    @Test func winterFollowsTheHemisphere() {   // Review Focus 3
        #expect(day(12, 15).isWinter && day(1, 10).isWinter && day(2, 28).isWinter)
        #expect(!day(3, 1).isWinter && !day(7, 10).isWinter)
        #expect(day(7, 10, south: true).isWinter)
        #expect(!day(12, 15, south: true).isWinter)
    }

    @Test func windowsWrapPastNewYear() {
        let newYear = (from: (12, 27), through: (1, 7))
        #expect(day(12, 31).within(from: newYear.from, through: newYear.through))
        #expect(day(1, 7).within(from: newYear.from, through: newYear.through))
        #expect(!day(1, 8).within(from: newYear.from, through: newYear.through))
        #expect(!day(12, 26).within(from: newYear.from, through: newYear.through))
        #expect(day(12, 20).within(from: (12, 20), through: (12, 26)))
        #expect(day(12, 26).within(from: (12, 20), through: (12, 26)))
        #expect(!day(12, 27).within(from: (12, 20), through: (12, 26)))
    }

    @Test func secondsToMidnight() {
        #expect(day(12, 31, at: 86390).secondsUntilMidnightEnding(month: 12, day: 31) == 10)
        #expect(day(12, 30, at: 86390).secondsUntilMidnightEnding(month: 12, day: 31) == nil)
    }

    @Test func dateJumpsJustUpdate() {   // Review Focus 5
        let brain = CatBrain(geometry: .make(.ansi), config: BrainConfig(), seed: 1, start: 0)
        brain.receive(LocalTime(month: 12, day: 31, secondsIntoDay: 100, southern: false), at: 1)
        brain.receive(LocalTime(month: 1, day: 2, secondsIntoDay: 100, southern: false), at: 2)
        #expect(brain.facts[CalendarDay.self].month == 1 && brain.facts[CalendarDay.self].day == 2)
    }

    @Test func southernRegions() {
        #expect(Hemisphere.isSouthern(region: "AU"))
        #expect(!Hemisphere.isSouthern(region: "US"))
        #expect(!Hemisphere.isSouthern(region: nil))
    }
}
