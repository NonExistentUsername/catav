import QuartzCore

public extension PropID {
    static let settledSnow = PropID("settledSnow")
}

/// Snow settling on the keyboard edge and the ear tips. Its fill is the ear caps' amount: it builds
/// over `earCycle` seconds, then the caps reset (the cat shakes them off when resting).
public struct SettledSnow: Prop {
    public static let earCycle: TimeInterval = 600

    public init() {}
    public var id: PropID { .settledSnow }
    public func state(_ facts: BrainFacts, at t: TimeInterval) -> Double? {
        guard let since = facts[Christmas.self].activeSince, facts.config.modules[ChristmasModule.snow] else { return nil }
        return (t - since).truncatingRemainder(dividingBy: Self.earCycle) / Self.earCycle
    }
    @MainActor public func makeDrawing(_ layout: CatLayout) -> any PropDrawing { SettledSnowDrawing(layout: layout) }
}

/// Placeholder until the signed-off art is ported (Task 3).
@MainActor
final class SettledSnowDrawing: PropDrawing {
    let parts: [PropPart]
    init(layout: CatLayout) {
        parts = [PropPart(anchor: .onKeyboard, layer: LayerKit.group(layout.canvas)),
                 PropPart(anchor: .leftEar, layer: LayerKit.group(layout.canvas)),
                 PropPart(anchor: .rightEar, layer: LayerKit.group(layout.canvas))]
    }
    func apply(_ pose: PropPose) {}
}
