import CoreGraphics
import Foundation

public extension Gesture {
    /// Both paws to the ears; the headphones snap on at "on"; a content slow blink.
    static let putOnHeadphones = Gesture(name: "putOnHeadphones", priority: .ambient,
                                         clip: ClipSpec("putOnHeadphones") { a in
        let up: [PoseChannel: CGFloat] = [.pawLWeight: 1, .pawRWeight: 1, .headY: -1, .earL: 0.3, .earR: 0.3, .eyeOpen: -0.2]
        return Clip(duration: 0.9, keys: [
            ClipKey(0),
            ClipKey(0.3, up, pawL: a.pawL(63, 68), pawR: a.pawR(137, 68)),   // out to the sides first, clear of the eyes
            ClipKey(0.45, up.merging([.earL: 0.2, .earR: 0.2]) { $1 }, pawL: a.pawL(65, 52), pawR: a.pawR(135, 52)),
            ClipKey(0.62, [.pawLWeight: 0.4, .pawRWeight: 0.4, .eyeSmile: 0.3, .eyeOpen: -0.3]),
            ClipKey(0.76, [.eyeOpen: -0.75, .eyeSmile: 0.45]),
            ClipKey(0.9),
        ], markers: [ClipMarker(name: "on", at: 0.45)])
    })
}

/// Puts the headphones on with a little flourish when the person starts wearing theirs and the cat
/// is awake. Ambient: held back while typing, and rate-limited by the attention budget.
public struct PutOnHeadphonesRule: ReactionRule {
    public init() {}
    public var gestures: [Gesture] { [.putOnHeadphones] }

    public func react(to stimulus: any Stimulus, _ facts: BrainFacts, at t: TimeInterval) -> Gesture? {
        guard let s = stimulus as? HeadphonesChanged, s.on, !facts[HeadphonesWorn.self].on,
              facts.asleepSince == nil else { return nil }
        return .putOnHeadphones
    }
}
