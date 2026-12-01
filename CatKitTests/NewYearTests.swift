import CoreGraphics
import Foundation
import QuartzCore
import Testing
@testable import CatKit

/// Facts on a date at a time of day (reported at brain time `at`), with New Year's options.
func newYearFacts(month: Int?, day: Int = 1, time: Double = 43200, at: TimeInterval = 0,
                  when: Double = 0, configure: (inout BrainConfig) -> Void = { _ in }) -> BrainFacts {
    var c = BrainConfig()
    c.modules[NewYearModule.when] = when
    configure(&c)
    var f = BrainFacts(config: c, start: 0)
    if let month {
        f[CalendarDay.self] = CalendarDay(known: true, month: month, day: day, secondsIntoDay: time, southern: false, reportedAt: at)
    }
    return f
}

@Suite struct NewYearWindowTests {
    @Test func decorationWindows() {
        let on = { (m: Int, d: Int, w: Double) in NewYearModule.decorated(newYearFacts(month: m, day: d, when: w)) }
        #expect(!on(12, 26, 0))
        #expect(on(12, 27, 0))
        #expect(on(1, 7, 0))
        #expect(!on(1, 8, 0))
        #expect(on(12, 1, 1))
        #expect(on(1, 15, 1))
        #expect(!on(1, 16, 1))
        #expect(NewYearModule.decorated(newYearFacts(month: nil, when: 2)))
        #expect(!NewYearModule.decorated(newYearFacts(month: nil, when: 0)))
    }

    @Test func fireworksEvening() {
        let s = { (m: Int, d: Int, time: Double, w: Double) in
            NewYearClock.secondsFromMidnight(newYearFacts(month: m, day: d, time: time, when: w), at: 0)
        }
        #expect(s(12, 31, 17 * 3600 + 3599, 0) == nil)
        #expect(s(12, 31, 18 * 3600, 0) == -21600)
        #expect(s(12, 31, 86390, 0) == -10)
        #expect(s(1, 1, 5, 0) == 5)
        #expect(s(1, 1, 1801, 0) == nil)
        #expect(s(6, 3, 21 * 3600, 2) == -10800)
        #expect(s(6, 4, 600, 2) == 600)
        #expect(s(12, 30, 21 * 3600, 1) == nil)
        #expect(s(12, 31, 21 * 3600, 1) == -10800)
        let off = NewYearClock.secondsFromMidnight(newYearFacts(month: 12, day: 31, time: 80000) { $0.modules[NewYearModule.fireworks] = false }, at: 0)
        #expect(off == nil)
        let moduleOff = NewYearClock.secondsFromMidnight(newYearFacts(month: 12, day: 31, time: 80000) { $0.modules.set(.newYear, on: false) }, at: 0)
        #expect(moduleOff == nil)
    }

    @Test func acrossTheDayChange() {
        let f = newYearFacts(month: 12, day: 31, time: 86399.8, at: 10)
        let s = NewYearClock.secondsFromMidnight(f, at: 10.4) ?? -1
        #expect(abs(s - 0.2) < 1e-9)
    }
}
