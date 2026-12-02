import CoreGraphics
import Foundation

public extension Mode {
    static let listening = Mode("listening")
    static let listeningWithHeadphones = Mode("listeningWithHeadphones")
}

public extension ModeSpec {
    /// Music playing (5 s in), the person not typing: a gentle head bob (`MusicBobLayer`).
    static let listening = ModeSpec(
        id: .listening, parent: .resting,
        traits: [UsesActivities(HoldOffActivities(cancelsCurrent: false)), FrameRatePreference.active,
                 StatusText(String(localized: "Listening along"))],
        entries: [Entry(when: When("MusicPlaying") { f, t in f[Music.self].playing(at: t) && !f[HeadphonesWorn.self].on },
                        rank: .ambient.above(.drowsy, .batteryLow).below(.batteryFlat, .listeningWithHeadphones))])

    /// The same with headphones on: eyes closed, a slow sway.
    static let listeningWithHeadphones = ModeSpec(
        id: .listeningWithHeadphones, parent: .resting,
        traits: [UsesActivities(HoldOffActivities(cancelsCurrent: false)), FrameRatePreference.active,
                 UsesPose(EyesClosedListening()), StatusText(String(localized: "Lost in the music"))],
        entries: [Entry(when: When("MusicInHeadphones") { f, t in f[Music.self].playing(at: t) && f[HeadphonesWorn.self].on },
                        rank: .ambient.above(.drowsy, .batteryLow, .listening).below(.batteryFlat))])
}

/// Eyes closed in a small smile.
public struct EyesClosedListening: PoseStrategy {
    public init() {}
    public func basePose(_ ctx: PoseContext) -> (pose: Pose, paws: [Paw: CGPoint]) {
        var (b, paws) = NeutralPose().basePose(ctx)
        b.eyeOpen = 0.05; b.eyeSmile = 0.4; b.earL = -0.05; b.earR = -0.05
        return (b, paws)
    }
}

/// Listening: a steady head bob at about 100 bpm (0.6 s); with headphones a slower sway (1.2 s).
/// Fades in over half a second.
struct MusicBobLayer: AnimationLayer {
    private var since: TimeInterval?
    private var sway = false

    mutating func enter(_ mode: ResolvedMode, from previous: ResolvedMode, _ ctx: inout AnimationContext) {
        let listening = mode.path.contains(.listening), headphones = mode.path.contains(.listeningWithHeadphones)
        since = listening || headphones ? ctx.now : nil
        sway = headphones
    }

    mutating func apply(_ frame: inout AnimationFrame, _ ctx: inout AnimationContext) {
        guard let since else { return }
        let t = ctx.now - since
        let fade = CGFloat(min(1, t / 0.5)) * ctx.motion
        if sway {
            let ph = 2 * Double.pi * t / 1.2
            frame.pose.headTilt += CGFloat(0.06 * sin(ph)) * fade
            frame.pose.headOffset.dx += CGFloat(1.0 * sin(ph)) * fade
        } else {
            let ph = 2 * Double.pi * t / 0.6
            frame.pose.headOffset.dy += CGFloat(1.2 * max(0, sin(ph))) * fade
            frame.pose.headTilt += CGFloat(0.03 * sin(ph / 2)) * fade
        }
    }
}
