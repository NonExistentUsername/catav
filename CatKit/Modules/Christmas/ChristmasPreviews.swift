import Foundation

public extension ChristmasModule {
    var previews: [BehaviorPreview] {
        [
            BehaviorPreview(id: "hatAndSnow", title: String(localized: "Hat and snow"),
                    when: String(localized: "Around Christmas, or as you set in “When”."),
                    setup: { c in   // the scene's subject, even if switched off
                        c.modules[ChristmasModule.hat] = true
                        c.modules[ChristmasModule.snow] = true
                    },
                    steps: [.send(LocalTime(month: 12, day: 24, secondsIntoDay: 43200, southern: false), at: 0.1)],
                    length: 8, shows: [.prop(.santaHat), .prop(.fallingSnow)]),
            // The caps fill over ten quiet minutes (skipped); the shake comes just after.
            BehaviorPreview(id: "shake", title: String(localized: "Snow shake"),
                    when: String(localized: "Snow settles on its ears while it sits still; then it shakes it off."),
                    setup: { c in
                        c.modules[ChristmasModule.when] = 2
                        c.modules[ChristmasModule.snow] = true
                    },
                    skip: 590, length: 15,
                    shows: [.prop(.settledSnow, fill: 0.9...1), .prop(.settledSnow, fill: 0...0.1)]),
        ]
    }
}
