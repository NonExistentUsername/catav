import Foundation

public extension RoutinesModule {
    var previews: [BehaviorPreview] {
        let when = String(localized: "Now and then while you’re away, between naps.")
        return [
            BehaviorPreview(id: "eat", title: String(localized: "Eats"), when: when, steps: [.play(.eatMeal, at: 0.5)],
                    length: 31, shows: [.activity(.eatMeal), .prop(.foodBowl)]),
            BehaviorPreview(id: "wash", title: String(localized: "Washes"), when: when, steps: [.play(.wash, at: 0.5)],
                    length: 25, shows: [.activity(.wash)]),
            BehaviorPreview(id: "paperClip", title: String(localized: "Paper clip"), when: when,
                            setup: { $0.modules[RoutinesModule.paperClip] = true }, steps: [.play(.batPaperClip, at: 0.5)],
                            length: 15, shows: [.activity(.batPaperClip), .prop(.paperClip)]),
            BehaviorPreview(id: "litter", title: String(localized: "Litter box"), when: when, steps: [.play(.litterTrip, at: 0.5)],
                    length: 17, shows: [.activity(.litterTrip), .prop(.litterPuffs)]),
        ]
    }
}
