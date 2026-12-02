import Foundation

public extension WelcomeBackModule {
    /// The absence shortened to a minute in the sandbox, so it fits the preview's skip.
    var previews: [BehaviorPreview] {
        [BehaviorPreview(id: "back", title: String(localized: "Back after hours"),
                         when: String(localized: "When you come back after the time you chose."),
                         setup: { $0.modules[WelcomeBackModule.after] = 60 },
                         skip: 62, steps: PreviewStep.key(.j, "j", at: 64), length: 6, shows: [.gesture(.welcomeBack)])]
    }
}
