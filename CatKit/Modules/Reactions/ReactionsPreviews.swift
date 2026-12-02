import Foundation

public extension ReactionsModule {
    var previews: [BehaviorPreview] {
        let pangram = "the quick brown fox jumps over the lazy dog "
        let deletes = (0..<6).flatMap { PreviewStep.key(.delete, "\u{7f}", at: 0.5 + 0.22 * Double($0)) }
        return [
            BehaviorPreview(id: "zone", title: String(localized: "In the zone"),
                    when: String(localized: "When you type fast and steady, its ears go forward."),
                    steps: PreviewStep.type(String(repeating: pangram, count: 4), from: 0.5, every: 0.11),
                    length: 12, shows: [.inZone]),
            BehaviorPreview(id: "deleteSpree", title: String(localized: "Delete spree"),
                    when: String(localized: "After a run of deletes, its ears go flat."),
                    steps: deletes, length: 4, shows: [.gesture(.earsFlat)]),
            BehaviorPreview(id: "enterTap", title: String(localized: "Nod at Return"),
                    when: String(localized: "When you press Return."),
                    steps: PreviewStep.type("ok", from: 0.5, every: 0.18) + PreviewStep.key(.return, "\r", at: 1.0),
                    length: 3, shows: [.gesture(.enterTap)]),
        ]
    }
}
