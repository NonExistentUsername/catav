import CoreGraphics
import QuartzCore

public extension PropID {
    static let nightLight = PropID("nightLight")
}

/// Night as a prop: no layers of its own; it dims the scene (`SceneLight`) by the night's amount.
public struct NightLight: Prop {
    public init() {}
    public var id: PropID { .nightLight }
    public func state(_ facts: BrainFacts, at t: TimeInterval) -> Double? {
        let a = facts[Night.self].amount
        return a > 0 ? a : nil
    }
    @MainActor public func makeDrawing(_ scene: PropScene) -> any PropDrawing { NightLightDrawing() }
}

@MainActor
final class NightLightDrawing: PropDrawing {
    let parts: [PropPart] = []
    private(set) var sceneLight: SceneLight?

    func apply(_ pose: PropPose) {
        let fade = min(1, max(0, pose.shown)) * (1 - pose.leaving)
        sceneLight = SceneLight(night: NightEyesModule.dim * CGFloat(pose.fill) * fade)
    }
}
