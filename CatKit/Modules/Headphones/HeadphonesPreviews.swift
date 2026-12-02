import Foundation

public extension HeadphonesModule {
    var previews: [BehaviorPreview] {
        [BehaviorPreview(id: "putOn", title: String(localized: "Puts them on"), when: String(localized: "When you wear headphones."),
                 steps: [.send(HeadphonesChanged(on: true), at: 0.8), .send(HeadphonesChanged(on: false), at: 6)],
                 length: 8, shows: [.gesture(.putOnHeadphones), .prop(.headphones)])]
    }
}
