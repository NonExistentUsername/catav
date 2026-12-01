import Testing
@testable import CatKit

@Suite struct VideoDetectionTests {
    private static let apps: [Int32: String] = [
        1: "com.dmytro.catav", 10: "com.apple.Safari", 20: "us.zoom.xos", 30: "com.apple.iWork.Keynote",
        40: "caffeinate", 50: "com.if.Amphetamine", 60: "com.sindresorhus.Lungo",
    ]
    private func watching(_ a: [Int32: [String]]) -> Bool {
        VideoDetection.isWatching(assertions: a, ownPID: 1) { Self.apps[$0] }   // bundle ID, else executable name
    }

    @Test func videoDetectionIgnoresCallsPresentationsAndCatav() {   // Review Focus 4
        #expect(watching([10: ["PreventUserIdleDisplaySleep"]]))
        #expect(!watching([1: ["PreventUserIdleDisplaySleep"]]))
        #expect(!watching([20: ["PreventUserIdleDisplaySleep"]]))
        #expect(!watching([30: ["NoDisplaySleepAssertion"]]))
        #expect(watching([20: ["PreventUserIdleDisplaySleep"], 10: ["NoDisplaySleepAssertion"]]))
        #expect(!watching([10: ["PreventUserIdleSystemSleep"]]))
        #expect(watching([99: ["NoDisplaySleepAssertion"]]))   // unknown process (a browser's media helper)
        #expect(!watching([:]))
    }

    @Test func keepAwakeToolsAreNotVideos() {   // Final review: caffeinate -d, Amphetamine… all day
        #expect(!watching([40: ["PreventUserIdleDisplaySleep"]]))
        #expect(!watching([50: ["PreventUserIdleDisplaySleep"]]))
        #expect(!watching([60: ["NoDisplaySleepAssertion"]]))
        #expect(watching([40: ["PreventUserIdleDisplaySleep"], 10: ["PreventUserIdleDisplaySleep"]]))
    }
}
