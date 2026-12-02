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
