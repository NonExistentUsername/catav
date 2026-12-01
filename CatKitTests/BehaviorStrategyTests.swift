import CoreGraphics
import Foundation
import Testing
@testable import CatKit

@Suite struct BehaviorStrategyTests {
    func facts(_ change: (inout BrainFacts) -> Void = { _ in }) -> BrainFacts {
        var f = BrainFacts(config: BrainConfig(), start: 0)
        change(&f)
        return f
    }

    // MARK: Transitions

    @Test func standardTableOrder() {
        let table = CatBehaviorTree.standard.transitions
        #expect(table.map(\.to) == [.dragged, .asleep, .coveringEyes, .petting, .breakNudge, .typing, .asleep, .drowsy, .idle])
        #expect(table[1].from == [.asleep])
        #expect(table.enumerated().allSatisfy { i, t in i == 1 || t.from == [.cat] })
    }

    @Test func sleepDueClearsAnExpiredNapRequest() {
        var f = facts { $0.napAt = 5; $0.lastKeyAt = 6 }
        #expect(!SleepDue().holds(&f, at: 7))
        #expect(f.napAt == nil)
        var napping = facts { $0.napAt = 5 }
        #expect(SleepDue().holds(&napping, at: 7))
        #expect(napping.napAt == 5)
    }

    @Test func sleepDueHonoursBedtimeScaling() {
        var f = facts { $0.bedtime = true }
        #expect(!SleepDue().holds(&f, at: 59.9))
        #expect(SleepDue().holds(&f, at: 60))
        var awake = facts()
        #expect(!SleepDue().holds(&awake, at: 119.9))
        #expect(SleepDue().holds(&awake, at: 120))
    }

    @Test func drowsyDelayIsCappedAtSixtySeconds() {
        var f = facts { $0.config.sleepDelay = 300 }
        #expect(!IdleBeyondDrowsyDelay().holds(&f, at: 59.9))
        #expect(IdleBeyondDrowsyDelay().holds(&f, at: 60))
        var short = facts { $0.config.sleepDelay = 40; $0.bedtime = true }
        #expect(!IdleBeyondDrowsyDelay().holds(&short, at: 9.9))
        #expect(IdleBeyondDrowsyDelay().holds(&short, at: 10))
    }

    @Test func breakDueMatchesBreakReminder() {
        var f = facts { $0.config.breakReminder = 3; $0.breaks.sessionStart = 0; $0.lastKeyAt = 3.5 }
        #expect(BreakDue().holds(&f, at: 3.5))
        #expect(BreakDue().holds(&f, at: 20))
        #expect(!BreakDue().holds(&f, at: 40))
        #expect(f.breaks.sessionStart == nil && f.breaks.nudgeStart == nil)
        var off = facts { $0.breaks.sessionStart = 0; $0.lastKeyAt = 3.5 }
        #expect(!BreakDue().holds(&off, at: 3.5))
    }

    @Test func simpleGuardsReadTheirFacts() {
        var f = facts { $0.dragged = true; $0.secureOn = true; $0.lastKeyboardAt = 1; $0.pettingUntil = 2; $0.lastKeyAt = 1 }
        #expect(IsDragged().holds(&f, at: 1))
        #expect(SecureInputWatched().holds(&f, at: 3.9) && !SecureInputWatched().holds(&f, at: 4))
        #expect(StrokeLingers().holds(&f, at: 1.9) && !StrokeLingers().holds(&f, at: 2))
        #expect(KeyedRecently().holds(&f, at: 2.4) && !KeyedRecently().holds(&f, at: 2.5))
        #expect(Always().holds(&f, at: 0))
    }
}
