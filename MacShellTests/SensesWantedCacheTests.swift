import Synchronization
import Testing
@testable import MacShell

/// `KeyboardBacklightModule.wantsReadings` and `VideoSense.wanted` run every 0.5 s on the idle
/// path through `CoreQuery.sensesWanted`; equal settings must not cost a bridge call each time.
/// The cache is tested on its own instance with a counting stand-in for the core (internal,
/// through `@testable`), so other tests' queries cannot disturb the count.
@Suite struct SensesWantedCacheTests {
    private final class Calls: Sendable {
        private let n = Mutex(0)
        func bump() { n.withLock { $0 += 1 } }
        var count: Int { n.withLock { $0 } }
    }

    private func counted() -> (CoreQuery.SensesWantedCache, Calls) {
        let calls = Calls()
        let cache = CoreQuery.SensesWantedCache { settings in
            calls.bump()
            return CoreQuery.SensesWanted(backlight: false, video: settings.isOn(.popcorn, default: false),
                                          battery: false, music: false)
        }
        return (cache, calls)
    }

    @Test func equalSettingsMakeOneBridgeQuery() {
        let (cache, calls) = counted()
        var settings = ModuleSettings()
        settings.set(.popcorn, on: true)
        for _ in 0..<10 { #expect(cache(settings)?.video == true) }
        #expect(calls.count == 1)
    }

    @Test func changedSettingsAskAgain() {
        let (cache, calls) = counted()
        var on = ModuleSettings()
        on.set(.popcorn, on: true)
        var off = on
        off.set(.popcorn, on: false)
        #expect(cache(on)?.video == true)
        #expect(cache(off)?.video == false)
        #expect(cache(off)?.video == false)
        #expect(calls.count == 2)
    }

    @Test func theWrappersAnswerFromTheCoreAndRepeat() {
        var settings = ModuleSettings()
        settings.set(.popcorn, on: true)
        let first = VideoSense.wanted(settings)
        #expect(first)
        for _ in 0..<5 { #expect(VideoSense.wanted(settings) == first) }
    }
}
