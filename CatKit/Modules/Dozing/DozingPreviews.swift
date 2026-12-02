import Foundation

public extension DozingModule {
    /// A one-minute "after", so the long stretch of typing is a skip.
    var previews: [BehaviorPreview] {
        let pangram = "the quick brown fox jumps over the lazy dog "
        let quick: @Sendable (inout BrainConfig) -> Void = { $0.modules[DozingModule.after] = 60 }
        return [
            BehaviorPreview(id: "nodOff", title: String(localized: "Nods off at the keys"),
                    when: String(localized: "After a long stretch of typing."), setup: quick, skip: 56,
                    steps: PreviewStep.type(String(repeating: pangram, count: 9), from: 1, every: 0.25),
                    length: 14, shows: [.mode(.dozingAtKeys)]),
            BehaviorPreview(id: "caught", title: String(localized: "Caught napping"),
                    when: String(localized: "When you stop typing while it dozes."), setup: quick, skip: 56,
                    // Typing stops at 64 s, a few seconds into the doze.
                    steps: PreviewStep.type(String(String(repeating: pangram, count: 6).prefix(252)), from: 1, every: 0.25),
                    length: 14, shows: [.mode(.dozingAtKeys), .gesture(.caughtNapping)]),
        ]
    }
}
