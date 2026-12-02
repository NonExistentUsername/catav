import Foundation

public extension BreakRemindersModule {
    /// A four-second "Every", so the nudge comes after a few words.
    var previews: [BehaviorPreview] {
        [BehaviorPreview(id: "nudge", title: String(localized: "The nudge"),
                 when: String(localized: "After the “Every” time of typing without a break."),
                 setup: { $0.modules[BreakRemindersModule.every] = 4 },
                 steps: PreviewStep.type(String(repeating: "keep going ", count: 2), from: 0.5, every: 0.3),
                 length: 10, shows: [.mode(.breakNudge)])]
    }
}
