import CoreGraphics
import Foundation
import Testing
@testable import CatKit

/// Coming back after hours away gets a greeting, once; a short absence doesn't.
@Suite struct WelcomeBackTests {
    private func cat(sleep: Bool, sleepDelay: Double = 900) -> TestCat {
        var c = BrainConfig()
        c.modules.set(.sleep, on: sleep)
        c.modules.set(.routines, on: false)
        c.sleepDelay = sleepDelay
        return TestCat(config: c, fps: 2)
    }
    private func count(_ c: TestCat, _ g: Gesture) -> Int { c.frames.filter { $0.output.gestures.contains(g) }.count }

    @Test func greetsAfterTwoHoursAway() {
        let c = cat(sleep: false)
        c.press(.a, at: 1)
        c.press(.a, at: 7202)
        c.run(until: 7206)
        #expect(count(c, .welcomeBack) == 1)
    }

    @Test func noGreetingAfterOneHourFiftyNine() {
        let c = cat(sleep: false)
        c.press(.a, at: 1)
        c.press(.a, at: 7141)
        c.run(until: 7146)
        #expect(count(c, .welcomeBack) == 0)
    }

    @Test func greetingReplacesTheWakeOnce() {   // Review Focus 5
        let c = cat(sleep: true)
        c.press(.a, at: 1)
        c.press(.a, at: 7300)
        c.run(until: 7305)
        #expect(count(c, .welcomeBack) == 1)
        #expect(count(c, .startle) == 0)
    }

    @Test func aShortNapStillStartles() {
        let c = cat(sleep: true, sleepDelay: 30)
        c.press(.a, at: 1)
        c.press(.a, at: 200)
        c.run(until: 204)
        #expect(count(c, .startle) == 1)
        #expect(count(c, .welcomeBack) == 0)
    }
}

/// The review's cases: a Mac that slept, a cat that was hidden, a nap and a pointer.
@Suite struct WelcomeBackReviewTests {
    private func brain(sleep: Bool) -> CatBrain {
        var c = BrainConfig()
        c.modules.set(.sleep, on: sleep)
        c.modules.set(.routines, on: false)
        c.sleepDelay = 900
        return CatBrain(geometry: .make(.ansi), config: c, seed: 1, start: 0)
    }
    private func key(_ b: CatBrain, at t: TimeInterval) {
        b.receive(KeyInput(kind: .down, code: .a, typesText: true), at: t)
        b.receive(KeyInput(kind: .up, code: .a, typesText: true), at: t + 0.05)
    }
    private func greetings(_ b: CatBrain, from: TimeInterval, to: TimeInterval) -> Int {
        var n = 0, t = from
        while t <= to { if b.tick(at: t).gestures.contains(.welcomeBack) { n += 1 }; t += 0.1 }
        return n
    }

    /// The brain's clock stops while the Mac sleeps: the app says how long it slept.
    @Test func aSleptMacCountsAsAway() {
        let b = brain(sleep: false)
        _ = b.tick(at: 0.1)
        key(b, at: 1)
        _ = b.tick(at: 1.2)
        b.receive(MacSlept(duration: 7300), at: 5)   // the lid closed overnight; brain time barely moved
        key(b, at: 6)
        #expect(greetings(b, from: 6.1, to: 8) == 1)
    }

    /// Hidden for two hours while the person kept typing (keys reach the brain, ticks don't): no return.
    @Test func typingWhileHiddenIsNoReturn() {
        let b = brain(sleep: false)
        _ = b.tick(at: 0.1)
        var t = 60.0
        while t <= 7200 { key(b, at: t); t += 60 }
        #expect(greetings(b, from: 7201, to: 7203) == 0)
    }

    /// Nap Now, back after hours: the pointer first (the cat stays asleep), then a key wakes it — one greeting.
    @Test func napNowThenPointerGreetsOnce() {
        let b = brain(sleep: true)
        _ = b.tick(at: 0.1)
        key(b, at: 1)
        b.receive(NapRequested(), at: 2)
        var n = greetings(b, from: 2.1, to: 30)
        b.receive(PointerMoved(point: CGPoint(x: 40, y: 150), overCat: false), at: 7300)
        b.receive(PointerMoved(point: CGPoint(x: 60, y: 150), overCat: false), at: 7300.2)
        n += greetings(b, from: 7300.3, to: 7305)
        key(b, at: 7305.5)
        n += greetings(b, from: 7305.6, to: 7308)
        #expect(n == 1)
    }
}
