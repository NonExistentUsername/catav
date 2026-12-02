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

@Suite struct FireworksTests {
    @Test func noFireworksBefore18() {
        let night = FireworksSchedule.night(seed: 1231)
        #expect(night.first!.time >= -21600)
        #expect(night.last!.time <= 1800)
        #expect(Fireworks().state(newYearFacts(month: 12, day: 31, time: 17 * 3600 + 3599), at: 0) == nil)
    }

    @Test func finaleAtMidnight() {
        let night = FireworksSchedule.night(seed: 1231)
        #expect(night.filter { $0.time >= 0 && $0.time <= 10 }.count == 12)
        #expect(night.filter { $0.time >= -10 && $0.time < 0 }.count <= 2)
        #expect(night.filter { $0.time < -30 }.count > 200)   // about one a minute from 18:00
        #expect(zip(night, night.dropFirst()).allSatisfy { $0.time <= $1.time })
    }

    @Test func scheduleIsTheSameEachRun() {
        #expect(FireworksSchedule.night(seed: 1231).map(\.time) == FireworksSchedule.night(seed: 1231).map(\.time))
        #expect(FireworksSchedule.night(seed: 1231).map(\.time) != FireworksSchedule.night(seed: 603).map(\.time))
    }

    @Test func fireworksPropOnlyThatEvening() {
        #expect(Fireworks().state(newYearFacts(month: 12, day: 30, time: 72000), at: 0) == nil)
        #expect(Fireworks().state(newYearFacts(month: 12, day: 31, time: 72000), at: 0) == 7200.0)   // 20:00 is 2 h after 18:00
    }

    /// A cat on Dec 31 at 20:00 (awake for long), and the first burst after it.
    private func evening(typing: Bool) -> (cat: TestCat, burst: Burst, at: TimeInterval) {
        var c = BrainConfig()
        c.sleepDelay = 3600
        let cat = TestCat(config: c, fps: 10)
        cat.send(LocalTime(month: 12, day: 31, secondsIntoDay: 72000, southern: false), at: 0)
        let burst = FireworksSchedule.night(seed: 1231).first { $0.time > -14400 + 5 }!
        let at = burst.time + 14400
        if typing { cat.type(String(repeating: "happy new year ", count: 20), from: at - 6, every: 0.2) }
        cat.run(until: at + 2)
        return (cat, burst, at)
    }

    @Test func catGlancesAtABurst() {
        let (cat, burst, at) = evening(typing: false)
        let glances = cat.frames.filter { $0.t >= at - 0.05 && $0.t <= at + 0.6 }.flatMap(\.output.gestures)
        #expect(glances == [burst.right ? .glanceUpRight : .glanceUpLeft])
        let before = cat.frames.filter { $0.t > at - 3 && $0.t < at - 0.05 }.flatMap(\.output.gestures)
        #expect(!before.contains(.glanceUpLeft) && !before.contains(.glanceUpRight))
    }

    @Test func noGlanceWhileTyping() {   // Review Focus 2
        let (cat, _, at) = evening(typing: true)
        let all = cat.frames.filter { $0.t >= at - 0.05 && $0.t <= at + 1 }.flatMap(\.output.gestures)
        #expect(!all.contains(.glanceUpLeft) && !all.contains(.glanceUpRight))
    }
}

@Suite struct MidnightTests {
    @MainActor @Test func countdownLightsZeroThenOne() {
        #expect(Countdown().state(newYearFacts(month: 12, day: 31, time: 86390), at: 0) == -10.0)
        #expect(Countdown().state(newYearFacts(month: 1, day: 1, time: 0), at: 0) == nil)
        #expect(Countdown().state(newYearFacts(month: 12, day: 31, time: 86380), at: 0) == nil)
        let d = CountdownDrawing()
        d.retheme(.ink)
        func lit(_ s: Double) -> [KeyCode] {
            d.apply(PropPose(id: .countdown, fill: s, shown: 1, drop: 0))
            return d.lighting.map { Array($0.keys.keys) } ?? []
        }
        #expect(lit(-10) == [.zero])
        #expect(lit(-9.5) == [.zero])
        #expect(lit(-9) == [.nine])
        #expect(lit(-1) == [.one])
        #expect(lit(-0.01) == [.one])
    }

    /// A cat whose clock reads `before` seconds to midnight on Dec 31 at brain time 0.
    private func night(before: Double = 100, sleepDelay: Double = 30, configure: (TestCat) -> Void = { _ in }) -> TestCat {
        var c = BrainConfig()
        c.sleepDelay = sleepDelay
        let cat = TestCat(config: c, fps: 5)
        cat.send(LocalTime(month: 12, day: 31, secondsIntoDay: 86400 - before, southern: false), at: 0)
        configure(cat)
        cat.run(until: before + 70)
        return cat
    }
    private func mode(_ cat: TestCat, atMidnightPlus s: Double, before: Double = 100) -> Mode {
        cat.frames.min { abs($0.t - (before + s)) < abs($1.t - (before + s)) }!.output.mode
    }
    private func sparklerStart(_ cat: TestCat) -> TimeInterval? {
        cat.frames.first { $0.output.startedActivity == .holdSparkler }?.t
    }

    @Test func sleepingCatWakesForMidnight() {   // Review Focus 1
        let cat = night()
        #expect(mode(cat, atMidnightPlus: -40) == .asleep)
        #expect(mode(cat, atMidnightPlus: -28) == .newYearsEve)
        let start = sparklerStart(cat) ?? -1
        #expect(start >= 100 && start < 101)
        #expect(mode(cat, atMidnightPlus: 62) != .newYearsEve)
    }

    @Test func napNowSleepsThroughIt() {
        let cat = night { $0.nap(at: 5) }
        #expect(mode(cat, atMidnightPlus: -28) == .asleep)
        #expect(mode(cat, atMidnightPlus: 5) == .asleep)
        #expect(sparklerStart(cat) == nil)
    }

    @Test func typingOutranksTheMood() {   // Review Focus 2
        let cat = night { $0.type(String(repeating: "auld lang syne ", count: 30), from: 60, every: 0.2) }   // s −40 … +50ish
        let typingEnds = 60 + Double(30 * 15) * 0.2 - 100   // seconds from midnight
        #expect(mode(cat, atMidnightPlus: -20) == .typing)
        #expect(mode(cat, atMidnightPlus: 5) == .typing)
        let start = sparklerStart(cat).map { $0 - 100 }
        if typingEnds < 50 {
            #expect((start ?? -1) >= typingEnds)
        } else {
            #expect(start == nil)
        }
    }

    @Test func typingPutsTheSparklerAway() {
        let cat = night { $0.type(String(repeating: "x", count: 40), from: 103, every: 0.2) }   // keys from 00:00:03
        let f = cat.frames.min { abs($0.t - 105) < abs($1.t - 105) }!
        #expect(f.output.mode == .typing)
        #expect(!f.output.props.contains { $0.id == .sparkler })
    }

    @Test func napNowPutsTheSparklerAway() {
        let cat = night { $0.nap(at: 103) }
        let f = cat.frames.min { abs($0.t - 105) < abs($1.t - 105) }!
        #expect(f.output.mode == .asleep)
        #expect(!f.output.props.contains { $0.id == .sparkler })
    }

    @Test func alwaysKeepsOneShowAcrossTheMonthTurn() {
        let before = NewYearClock.evening(newYearFacts(month: 2, day: 28, time: 86399.8, at: 0, when: 2), at: 0.4)
        let after = NewYearClock.evening(newYearFacts(month: 3, day: 1, time: 0.2, at: 0, when: 2), at: 0)
        #expect(before?.seed == after?.seed)
        var c = BrainConfig()
        c.sleepDelay = 900
        c.modules[NewYearModule.when] = 2
        let cat = TestCat(config: c, fps: 5)
        cat.send(LocalTime(month: 2, day: 28, secondsIntoDay: 86400 - 5, southern: false), at: 0)
        cat.send(LocalTime(month: 3, day: 1, secondsIntoDay: 0.2, southern: false), at: 5.2)
        cat.run(until: 40)
        #expect(cat.frames.filter { $0.output.startedActivity == .holdSparkler }.count == 1)
    }

    @Test func fireworksAndCountdownShowWhileTyping() {   // scenery always plays
        let cat = night { $0.type(String(repeating: "x", count: 200), from: 80, every: 0.2) }
        let f = cat.frames.min { abs($0.t - 95) < abs($1.t - 95) }!
        #expect(f.output.mode == .typing)
        #expect(f.output.props.contains { $0.id == .countdown })
        #expect(f.output.props.contains { $0.id == .fireworks })
    }
}
