import Foundation

public extension MusicModule {
    var previews: [BehaviorPreview] {
        let music = AudioActivityChanged(activity: AudioActivity(musicApp: true, browser: false, microphone: false))
        return [
            BehaviorPreview(id: "music", title: String(localized: "Music"),
                            when: String(localized: "While music plays, and you’re not typing."),
                            steps: [.send(music, at: 0.3)], length: 10, shows: [.mode(.listening)]),
            BehaviorPreview(id: "headphones", title: String(localized: "With headphones"),
                            when: String(localized: "While music plays in your headphones."),
                            setup: { $0.modules.set(.headphones, on: true) },   // so the cat wears its own pair too
                            steps: [.send(HeadphonesChanged(on: true), at: 0.2), .send(music, at: 0.3)], length: 10,
                            shows: [.mode(.listeningWithHeadphones)]),
        ]
    }
}
