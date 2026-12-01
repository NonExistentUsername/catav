import QuartzCore

public extension PropID {
    static let teaMug = PropID("teaMug")
}

/// The winter tea mug: shown instead of the popcorn bucket when the session's snack is tea.
public struct TeaMug: Prop {
    public init() {}
    public var id: PropID { .teaMug }
    public func state(_ facts: BrainFacts, at t: TimeInterval) -> Double? {
        let p = facts[Popcorn.self]
        return p.settled(at: t) && p.snack == .tea ? p.fill : nil
    }
    @MainActor public func makeDrawing(_ layout: CatLayout) -> any PropDrawing { TeaMugDrawing(layout: layout) }
}

/// Placeholder until the signed-off art is ported (Task 3).
@MainActor
final class TeaMugDrawing: PropDrawing {
    let parts: [PropPart]
    init(layout: CatLayout) { parts = [PropPart(anchor: .scene, layer: LayerKit.group(layout.canvas))] }
    func apply(_ pose: PropPose) {}
}
