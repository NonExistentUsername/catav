import CoreGraphics
import Foundation

public extension Gesture {
    /// A quick look up at a firework to the left or right: eyes wide, ears perked, head lifted a little.
    static let glanceUpLeft = Gesture(name: "glanceUpLeft", priority: .ambient, clip: glanceClip("glanceUpLeft", side: -1))
    static let glanceUpRight = Gesture(name: "glanceUpRight", priority: .ambient, clip: glanceClip("glanceUpRight", side: 1))

    private static func glanceClip(_ name: String, side: CGFloat) -> ClipSpec {
        ClipSpec(name) { _ in
            let look: [PoseChannel: CGFloat] = [.gazeX: 0.6 * side, .gazeY: -0.75, .eyeOpen: 0.15, .pupil: 0.25,
                                                .earL: -0.2, .earR: -0.2, .headY: -1.4, .headX: 0.8 * side, .headTilt: 0.04 * side]
            return Clip(duration: 1.4, keys: [ClipKey(0), ClipKey(0.22, look), ClipKey(1.0, look), ClipKey(1.4)])
        }
    }
}

/// The cat glances up at each burst while it's awake. An ambient gesture: rate-limited, and never
/// while the person types.
public struct GlanceUpRule: ReactionRule {
    public init() {}
    public var gestures: [Gesture] { [.glanceUpLeft, .glanceUpRight] }
    public func tick(_ facts: BrainFacts, at t: TimeInterval) -> Gesture? {
        guard let b = facts[NewYearFact.self].burstNow, facts.asleepSince == nil else { return nil }
        return b.right ? .glanceUpRight : .glanceUpLeft
    }
}
