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

@Suite struct GarlandTests {
    private func b(_ mode: Int, _ bulb: Int, _ t: TimeInterval) -> Double {
        GarlandLights.brightness(mode: mode, bulb: bulb, count: 60, t: t)
    }

    @Test func steadyIsConstant() {
        for t in stride(from: 0.0, to: 20, by: 0.37) { for i in [0, 7, 59] { #expect(b(1, i, t) == 1) } }
    }

    @Test func chaseStepsOneBulbEvery300ms() {
        #expect(b(4, 0, 0.05) == 1)
        #expect(b(4, 1, 0.05) < 0.5)
        #expect(b(4, 1, 0.35) == 1)
        #expect(b(4, 0, 0.35) < 0.5)
        #expect(b(4, 3, 0.05) == 1)   // one in three
    }

    @Test func alternatingSwapsEvery600ms() {
        #expect(b(6, 0, 0.1) == 1 && b(6, 1, 0.1) < 0.5)
        #expect(b(6, 1, 0.7) == 1 && b(6, 0, 0.7) < 0.5)
    }

    @Test func slowFadeBreathesTogether() {
        var seen: Set<Int> = []
        for t in stride(from: 0.0, to: 4, by: 0.25) {
            #expect(b(3, 0, t) == b(3, 31, t))
            seen.insert(Int(b(3, 0, t) * 10))
        }
        #expect(seen.count >= 5)
    }

    @Test func modesStayInRange() {
        for m in 0...7 { for i in 0..<60 { for t in stride(from: 0.0, to: 61, by: 0.53) {
            let v = b(m, i, t)
            #expect(v >= 0.15 && v <= 1)
        } } }
    }

    @Test func combinationChangesEvery30s() {
        // In each 30 s block it follows one of the seven modes, and the next block another one.
        let first = (0..<60).map { b(0, $0, 10) }, firstSteady = (0..<60).map { b(1, $0, 10) }
        #expect(first == firstSteady)
        let second = (0..<60).map { b(0, $0, 40) }, secondTwinkle = (0..<60).map { b(2, $0, 40) }
        #expect(second == secondTwinkle)
    }

    @MainActor @Test func garlandFollowsTheKeyboard() {   // Review Focus 4
        for layout in [PhysicalLayout.ansi, .iso, .jis] {
            let scene = PropScene(layout: .standard, geometry: .make(layout))
            let d = GarlandDrawing(scene: scene)
            #expect(d.routeBounds.contains(scene.keyboard.insetBy(dx: 2.5, dy: 2.5)))
            #expect(d.bulbCount > 40)
        }
    }

    @Test func garlandShowsInWindowAndHidesWithItsToggle() {
        func has(_ f: BrainFacts) -> Bool { Garland().state(f, at: 0) != nil }
        #expect(has(newYearFacts(month: 12, day: 28)))
        #expect(!has(newYearFacts(month: 12, day: 20)))
        #expect(!has(newYearFacts(month: 12, day: 28) { $0.modules[NewYearModule.garlands] = false }))
        let v = Garland().variant(newYearFacts(month: 12, day: 28) { $0.modules[NewYearModule.colors] = 4; $0.modules[NewYearModule.lightMode] = 6 }, at: 0)
        #expect(v == 46)
    }
}

@Suite struct HolidayScarfTests {
    @Test func scarfInWindowAndToggle() {
        func has(_ f: BrainFacts) -> Bool { HolidayScarf().state(f, at: 0) != nil }
        #expect(has(newYearFacts(month: 1, day: 3)))
        #expect(!has(newYearFacts(month: 1, day: 9)))
        #expect(!has(newYearFacts(month: 1, day: 3) { $0.modules[NewYearModule.scarf] = false }))
    }

    @MainActor @Test func scarfStandsInForABowTie() {   // Review Focus 5
        let r = CatRenderer(geometry: .make(.ansi), theme: CatTheme(accessory: .bowTie))
        var pose = Pose()
        pose.props = [PropPose(id: .holidayScarf, fill: 1, shown: 1, drop: 0)]
        r.apply(pose)
        #expect(!r.themeNeckShown)
        #expect(r.propDrawing(.holidayScarf)!.parts.allSatisfy { $0.anchor == .neck })
        pose.props = []
        r.apply(pose)
        #expect(r.themeNeckShown)
    }
}
