import Foundation
import Testing
@testable import CatKit

@Suite struct RoutinesTests {
    /// An idle cat (no input at all) with routines configured, run at `fps` until `end`.
    private func cat(often: Double = 1, eats: Bool = true, washes: Bool = true, litter: Bool = true,
                     paperClip: Bool = true, sleepDelay: Double = 120, fps: Double = 2, until end: Double,
                     configure: (TestCat) -> Void = { _ in }) -> TestCat {
        var c = BrainConfig()
        c.sleepDelay = sleepDelay
        c.modules[RoutinesModule.often] = often
        c.modules[RoutinesModule.eats] = eats
        c.modules[RoutinesModule.washes] = washes
        c.modules[RoutinesModule.litter] = litter
        c.modules[RoutinesModule.paperClip] = paperClip
        let cat = TestCat(config: c, fps: fps)
        configure(cat)
        cat.run(until: end)
        return cat
    }
    private func started(_ cat: TestCat) -> [(t: TimeInterval, a: Activity)] {
        cat.frames.compactMap { f in f.output.startedActivity.map { (f.t, $0) } }
            .filter { [Activity.eatMeal, .wash, .litterTrip].contains($0.a) }
    }

    @Test func nothingBefore90Seconds() {
        let c = cat(often: 2, fps: 10, until: 89)
        #expect(!c.frames.contains { $0.output.mode == .routine })
    }

    @Test func aRoutinePlaysAndEnds() {
        let c = cat(often: 2, eats: false, litter: false, sleepDelay: 3600, until: 1500)
        let first = started(c).first
        #expect(first?.a == .wash)
        guard let t0 = first?.t else { return }
        #expect(t0 >= 90)
        let inRoutine = c.frames.filter { $0.t > t0 + 1 && $0.t < t0 + Activity.wash.duration - 1 }
        #expect(inRoutine.allSatisfy { $0.output.mode == .routine })
        let after = c.frames.first { $0.t > t0 + Activity.wash.duration + 1 }
        #expect(after?.output.mode != .routine)
    }

    @Test func togglesAreHonoured() {
        let c = cat(often: 2, washes: false, litter: false, until: 3 * 3600)
        let s = started(c)
        #expect(!s.isEmpty)
        #expect(s.allSatisfy { $0.a == .eatMeal })
    }

    @Test func cooldowns() {   // Review Focus 4: a long absence
        let c = cat(often: 2, fps: 1, until: 6 * 3600)
        #expect(started(c).count >= 4)            // routines did happen …
        #expect(Set(started(c).map(\.a.name)).count == 3)   // … all three kinds
        let eats = started(c).filter { $0.a == .eatMeal }.map(\.t)
        let litters = started(c).filter { $0.a == .litterTrip }.map(\.t)
        #expect(zip(eats, eats.dropFirst()).allSatisfy { $1 - $0 >= 2 * 3600 })
        #expect(zip(litters, litters.dropFirst()).allSatisfy { $1 - $0 >= 3 * 3600 })
        #expect(c.frames.filter { $0.output.mode == .asleep }.count > c.frames.count / 2)   // naps fill the rest
    }

    @Test func wakesBetweenNaps() {
        let c = cat(often: 2, sleepDelay: 30, fps: 1, until: 2 * 3600)
        let s = started(c)
        // The cat fell asleep at 30 s, before any routine could start; one came between naps.
        #expect(s.contains { $0.t > 900 })
        guard let t = s.first(where: { $0.t > 900 })?.t else { return }
        #expect(c.frames.contains { $0.t > t - 60 && $0.t < t - 2 && $0.output.mode == .asleep })
        #expect(c.frames.contains { $0.t > t + 40 && $0.output.mode == .asleep })
    }

    @Test func napNowIsNeverInterrupted() {
        let c = cat(often: 2, fps: 1, until: 2 * 3600) { $0.nap(at: 1) }
        #expect(!c.frames.contains { $0.output.mode == .routine })
    }

    @Test func typingEndsItAtOnce() {   // Review Focus 1
        let probe = cat(often: 2, washes: false, litter: false, sleepDelay: 3600, fps: 10, until: 1500)
        guard let t0 = started(probe).first?.t else { Issue.record("no meal"); return }
        let c = cat(often: 2, washes: false, litter: false, sleepDelay: 3600, fps: 10, until: t0 + 8) {
            $0.press(.a, at: t0 + 5)
        }
        let after = c.frames.first { $0.t > t0 + 5.15 }
        #expect(after?.output.mode == .typing)
        #expect(!(after?.output.props.contains { $0.id == .foodBowl } ?? true))
    }

    @Test func theAppsIdleReportsDontLookLikeAReturn() {
        // The app reports idle time every 0.5 s from another clock: "now − idle" creeps by a few
        // milliseconds. That's the same absence, not the person coming back.
        let c = cat(often: 2, sleepDelay: 3600, fps: 2, until: 1500) { cat in
            for k in 0..<3000 {
                let t = Double(k) * 0.5
                let creep = Double(k % 7) * 0.002 + Double(k) * 0.00001
                cat.send(ActivityReport(sinceAnyInput: max(0, t - creep), sinceKeyboard: max(0, t - creep)), at: t)
            }
        }
        #expect(!started(c).isEmpty)
        // And the schedule sees one absence throughout, not a new one at every report.
        var config = BrainConfig()
        config.sleepDelay = 3600
        config.modules[RoutinesModule.often] = 2
        let brain = CatBrain(geometry: .make(.ansi), config: config, seed: 1, start: 0)
        var absences: Set<Double> = []
        for k in 1..<1200 {
            let t = Double(k) * 0.5
            let creep = Double(k % 7) * 0.002 + Double(k) * 0.00001
            brain.receive(ActivityReport(sinceAnyInput: max(0, t - creep), sinceKeyboard: max(0, t - creep)), at: t)
            _ = brain.tick(at: t)
            if let a = brain.facts[Routines.self].absenceOf { absences.insert(a) }
        }
        #expect(absences.count == 1)
    }

    /// The time of the first meal for this configuration (the same run, picked by the schedule).
    private func firstMeal() -> TimeInterval? {
        started(cat(often: 2, washes: false, litter: false, sleepDelay: 3600, fps: 10, until: 1500)).first?.t
    }

    @Test func thePointerEndsAMealAtOnce() {   // Review Focus 1
        guard let t0 = firstMeal() else { Issue.record("no meal"); return }
        let c = cat(often: 2, washes: false, litter: false, sleepDelay: 3600, fps: 10, until: t0 + 9) {
            $0.pointer(CGPoint(x: 30, y: 30), at: t0 + 4.9)   // the mouse moves
            $0.pointer(CGPoint(x: 60, y: 40), at: t0 + 5)
        }
        let after = c.frames.first { $0.t > t0 + 5.8 }!
        #expect(after.pose.headOffset.dy < 6)
        #expect(!after.output.props.contains { $0.id == .foodBowl })
    }

    @Test func pettingEndsAMealAtOnce() {
        guard let t0 = firstMeal() else { Issue.record("no meal"); return }
        let c = cat(often: 2, washes: false, litter: false, sleepDelay: 3600, fps: 10, until: t0 + 9) {
            $0.stroke(from: t0 + 5, to: t0 + 8)
        }
        let after = c.frames.first { $0.t > t0 + 6 }!
        #expect(after.pose.headOffset.dy < 6)
    }

    @Test func thePointerBringsAHiddenCatBackUp() {
        let probe = cat(often: 2, eats: false, washes: false, sleepDelay: 3600, fps: 10, until: 1500)
        guard let t0 = started(probe).first?.t else { Issue.record("no litter trip"); return }
        let c = cat(often: 2, eats: false, washes: false, sleepDelay: 3600, fps: 10, until: t0 + 9) {
            $0.pointer(CGPoint(x: 30, y: 30), at: t0 + 5.9)   // the mouse moves
            $0.pointer(CGPoint(x: 60, y: 40), at: t0 + 6)
        }
        #expect(c.frames.first { $0.t > t0 + 5.5 }!.pose.duck > 0.9)
        #expect(c.frames.first { $0.t > t0 + 6.7 }!.pose.duck < 0.05)
    }

    @Test func aVideoKeepsTheCatWatching() {   // Review Focus 5: the video's mood outranks a routine
        let c = cat(often: 2, sleepDelay: 3600, fps: 2, until: 1800) { $0.send(VideoPlayingChanged(on: true), at: 1) }
        #expect(started(c).isEmpty)
    }

    @Test func bedtimeMakesRoutinesRare() {   // Review Focus 3
        let day = started(cat(often: 1, sleepDelay: 120, fps: 1, until: 8 * 3600)).count
        let night = started(cat(often: 1, sleepDelay: 120, fps: 1, until: 8 * 3600) { $0.send(BedtimeChanged(on: true), at: 0) }).count
        #expect(night * 2 < day)
    }

    @Test func howOftenScalesRoutines() {
        let rarely = started(cat(often: 0, sleepDelay: 120, fps: 1, until: 8 * 3600)).count
        let often = started(cat(often: 2, sleepDelay: 120, fps: 1, until: 8 * 3600)).count
        #expect(rarely < often)
    }

    @Test func noRoutineTheMomentTimeJumpsWhileAsleep() {   // a display wake: the overdue timer doesn't fire at once
        var config = BrainConfig()
        config.sleepDelay = 30
        config.modules[RoutinesModule.often] = 2
        let brain = CatBrain(geometry: .make(.ansi), config: config, seed: 1, start: 0)
        for k in 0..<200 { _ = brain.tick(at: Double(k) * 0.5) }   // asleep by 30 s
        let jump = brain.tick(at: 5000)
        let next = brain.tick(at: 5000.1)
        #expect(jump.mode == .asleep && next.mode == .asleep)
        #expect(brain.facts[Routines.self].due == nil)
    }

    @Test func allTogglesOffNapsAsBefore() {   // Review Focus 2
        let c = cat(often: 2, eats: false, washes: false, litter: false, paperClip: false, until: 3600)
        #expect(!c.frames.contains { $0.output.mode == .routine })
    }
    @Test func paperClipToggleIsHonoured() {
        let c = cat(often: 2, eats: false, washes: false, litter: false, until: 6 * 3600)
        let clips = c.frames.compactMap { f in f.output.startedActivity.map { (f.t, $0) } }
            .filter { [Activity.eatMeal, .wash, .litterTrip, .batPaperClip].contains($0.1) }
        #expect(!clips.isEmpty)
        #expect(clips.allSatisfy { $0.1 == .batPaperClip })
        let times = clips.map(\.0)
        #expect(zip(times, times.dropFirst()).allSatisfy { $1 - $0 >= 6 * 3600 - 1 })
    }
}

@Suite struct RoutineArtTests {
    private func cat(_ a: Activity, at t: TimeInterval = 1, until end: TimeInterval, keyAt: TimeInterval? = nil) -> TestCat {
        var c = BrainConfig()
        c.sleepDelay = 3600
        let cat = TestCat(config: c, fps: 10)
        cat.play(a, at: t)
        if let keyAt { cat.press(.a, at: keyAt) }
        cat.run(until: end)
        return cat
    }
    private func frame(_ c: TestCat, _ t: TimeInterval) -> TestCat.Frame { c.frames.min { abs($0.t - t) < abs($1.t - t) }! }
    private func prop(_ c: TestCat, _ t: TimeInterval, _ id: PropID) -> PropState? { frame(c, t).output.props.first { $0.id == id } }

    @Test func bowlShowsWhileEating() {
        let c = cat(.eatMeal, until: 34)
        #expect(prop(c, 0.5, .foodBowl) == nil)
        let early = prop(c, 5, .foodBowl)?.fill ?? -1, late = prop(c, 26, .foodBowl)?.fill ?? -1
        #expect(early > late && late > 0)
        #expect(prop(c, 32.5, .foodBowl) == nil)
    }

    @Test func puffsShowDuringTheLitterTrip() {
        let c = cat(.litterTrip, until: 19)
        let p = prop(c, 7, .litterPuffs)
        #expect(p != nil)
        #expect(abs((p?.fill ?? 0) - 6) < 0.2)   // seconds into the trip
        #expect(prop(c, 18, .litterPuffs) == nil)
    }

    @Test func duckReturnsToZero() {
        let c = cat(.litterTrip, until: 19)
        let low = c.frames.filter { $0.t > 4 && $0.t < 11 }.map(\.pose.duck)
        #expect((low.max() ?? 0) > 0.99)
        #expect(frame(c, 13.5).pose.duck < 0.01)
        #expect(frame(c, 18).pose.duck == 0)
    }

    @Test func napNowPutsTheBowlAway() {   // even a requested meal, with no other input
        var c = BrainConfig()
        c.sleepDelay = 3600
        let cat = TestCat(config: c, fps: 10)
        cat.play(.eatMeal, at: 1)
        cat.nap(at: 6)
        cat.run(until: 9)
        let f = frame(cat, 7.5)
        #expect(f.output.mode == .asleep)
        #expect(!f.output.props.contains { $0.id == .foodBowl })
    }

    @Test func typingDuringTheLitterTripPopsTheCatUp() {   // Review Focus 1
        let c = cat(.litterTrip, until: 9, keyAt: 7)
        #expect(frame(c, 6.5).pose.duck > 0.9)
        #expect(frame(c, 7.6).pose.duck < 0.05)
        #expect(prop(c, 7.6, .litterPuffs) == nil)
    }

    // MARK: The paper clip

    @Test func paperClipPlaysAndFallsOff() {
        let c = cat(.batPaperClip, until: 16)
        #expect(prop(c, 0.5, .paperClip) == nil)
        #expect(prop(c, 4, .paperClip) != nil)
        #expect(prop(c, 11, .paperClip) != nil)
        #expect(prop(c, 15.5, .paperClip) == nil)
    }

}
