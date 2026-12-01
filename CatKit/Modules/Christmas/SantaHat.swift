import QuartzCore

public extension PropID {
    static let santaHat = PropID("santaHat")
}

/// The Santa hat, on the head while it's Christmas and the hat option is on.
public struct SantaHat: Prop {
    public init() {}
    public var id: PropID { .santaHat }
    public func state(_ facts: BrainFacts, at t: TimeInterval) -> Double? {
        facts[Christmas.self].activeSince != nil && facts.config.modules[ChristmasModule.hat] ? 1 : nil
    }
    @MainActor public func makeDrawing(_ layout: CatLayout) -> any PropDrawing { SantaHatDrawing(layout: layout) }
}

/// Placeholder until the signed-off art is ported (Task 3).
@MainActor
final class SantaHatDrawing: PropDrawing {
    let parts: [PropPart]
    init(layout: CatLayout) { parts = [PropPart(anchor: .head, layer: LayerKit.group(layout.canvas))] }
    func apply(_ pose: PropPose) {}
}
