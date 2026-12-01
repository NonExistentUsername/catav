import QuartzCore

public extension PropID {
    static let fallingSnow = PropID("fallingSnow")
}

/// Gentle snow falling in the cat's corner while it's Christmas and the snow option is on.
public struct FallingSnow: Prop {
    public init() {}
    public var id: PropID { .fallingSnow }
    public func state(_ facts: BrainFacts, at t: TimeInterval) -> Double? {
        facts[Christmas.self].activeSince != nil && facts.config.modules[ChristmasModule.snow] ? 1 : nil
    }
    @MainActor public func makeDrawing(_ layout: CatLayout) -> any PropDrawing { FallingSnowDrawing(layout: layout) }
}

/// Placeholder until the signed-off art is ported (Task 3).
@MainActor
final class FallingSnowDrawing: PropDrawing {
    let parts: [PropPart]
    init(layout: CatLayout) {
        parts = [PropPart(anchor: .backdrop, layer: LayerKit.group(layout.canvas)),
                 PropPart(anchor: .foreground, layer: LayerKit.group(layout.canvas))]
    }
    func apply(_ pose: PropPose) {}
}
