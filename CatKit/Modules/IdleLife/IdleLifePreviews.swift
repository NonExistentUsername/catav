import Foundation

public extension IdleLifeModule {
    var previews: [BehaviorPreview] {
        let when = String(localized: "Now and then when you’re not typing.")
        let scenes: [(String, String, Activity)] = [
            ("stretch", String(localized: "Stretch"), .stretch),
            ("yawn", String(localized: "Yawn"), .yawn),
            ("groom", String(localized: "Groom"), .groom),
            ("slowBlink", String(localized: "Slow blink"), .slowBlink),
            ("lookAround", String(localized: "Look around"), .lookAround),
            ("earTwitch", String(localized: "Ear twitch"), .earTwitch),
            ("tailCurl", String(localized: "Tail curl"), .tailCurl),
            ("sitShift", String(localized: "Shifts position"), .sitShift),
        ]
        return scenes.map { id, title, a in
            BehaviorPreview(id: id, title: title, when: when, steps: [.play(a, at: 0.5)], length: a.duration + 1, shows: [.activity(a)])
        }
    }
}
