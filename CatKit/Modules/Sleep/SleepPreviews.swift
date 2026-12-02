import Foundation

public extension SleepModule {
    /// A short "Fall asleep after" (30 s), so the wait is a few seconds of skip.
    var previews: [BehaviorPreview] {
        let quick: @Sendable (inout BrainConfig) -> Void = { $0.sleepDelay = 30 }
        return [
            BehaviorPreview(id: "fallAsleep", title: String(localized: "Falls asleep"),
                    when: String(localized: "When you’ve been away for the “Fall asleep after” time."),
                    setup: quick, skip: 12, length: 25, shows: [.mode(.drowsy), .mode(.asleep)]),
            BehaviorPreview(id: "wake", title: String(localized: "Wakes with a start"),
                    when: String(localized: "When you type while it’s asleep."),
                    setup: quick, skip: 31, steps: PreviewStep.key(.j, "j", at: 34), length: 6,
                    shows: [.mode(.asleep), .gesture(.startle)]),
        ]
    }
}
