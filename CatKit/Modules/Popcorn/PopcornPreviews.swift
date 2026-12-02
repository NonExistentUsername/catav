import Foundation

public extension PopcornModule {
    /// A video starts; the snack is forced so each scene shows its own (tea needs no winter date).
    var previews: [BehaviorPreview] {
        let video: [PreviewStep] = [.send(VideoPlayingChanged(on: true), at: 0.5)]
        return [
            BehaviorPreview(id: "popcorn", title: String(localized: "Popcorn"), when: String(localized: "While a video plays."),
                    setup: { $0.modules[PopcornModule.snack] = 1 }, steps: video, length: 12,
                    shows: [.mode(.watchingVideo), .prop(.popcornBucket)]),
            BehaviorPreview(id: "tea", title: String(localized: "Winter tea"), when: String(localized: "While a video plays, in winter."),
                    setup: { $0.modules[PopcornModule.snack] = 2 }, steps: video, length: 12,
                    shows: [.mode(.watchingVideo), .prop(.teaMug)]),
        ]
    }
}
