import CoreGraphics
import Foundation

/// The pointer: its last position, mouse movement as input, and stroking (petting).
public struct PointerProjection: Projection {
    private var stroke = StrokeDetector()

    public init() {}

    public mutating func receive(_ stimulus: any Stimulus, _ facts: inout BrainFacts, at t: TimeInterval) {
        guard let moved = stimulus as? PointerMoved else { return }
        guard let p = moved.point else { facts.lastPointer = nil; stroke.reset(); return }
        if let last = facts.lastPointer, last.distance(to: p) > 1 { facts.lastInputAt = max(facts.lastInputAt, t) }
        facts.lastPointer = p
        if stroke.add(point: p, overCat: moved.overCat, at: t) {
            facts.pettingUntil = t + CatBrain.pettingLinger
            facts.lastStrokeAt = t
            facts.lastInputAt = max(facts.lastInputAt, t)
        }
    }
}
