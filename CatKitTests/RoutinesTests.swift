import Foundation
import Testing
@testable import CatKit

@Suite struct RoutinesTests {
    /// An idle cat (no input at all) with routines configured, run at `fps` until `end`.
    private func cat(often: Double = 1, eats: Bool = true, washes: Bool = true, litter: Bool = true,
                     sleepDelay: Double = 120, fps: Double = 2, until end: Double,
                     configure: (TestCat) -> Void = { _ in }) -> TestCat {
        var c = BrainConfig()
        c.sleepDelay = sleepDelay
        c.modules[RoutinesModule.often] = often
        c.modules[RoutinesModule.eats] = eats
        c.modules[RoutinesModule.washes] = washes
        c.modules[RoutinesModule.litter] = litter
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

    @Test func allTogglesOffNapsAsBefore() {   // Review Focus 2
        let c = cat(often: 2, eats: false, washes: false, litter: false, until: 3600)
        #expect(!c.frames.contains { $0.output.mode == .routine })
    }
}
