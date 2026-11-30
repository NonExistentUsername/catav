import CoreGraphics
import Foundation

/// Recognises "stroking": the pointer sweeping back and forth over the cat's head or back.
public struct StrokeDetector: Sendable {
    public static let minTravel: CGFloat = 2.5      // canvas units between direction reversals
    public static let window: TimeInterval = 1.5
    public static let reversalsNeeded = 3

    private var lastX: CGFloat?
    private var extremeX: CGFloat = 0
    private var direction: CGFloat = 0
    private var reversals: [TimeInterval] = []

    public init() {}

    /// Feed a pointer sample (canvas units). Returns true while the user is stroking.
    public mutating func add(point: CGPoint, overCat: Bool, at t: TimeInterval) -> Bool {
        guard overCat else { reset(); return false }
        defer { lastX = point.x }
        reversals.removeAll { $0 < t - Self.window }
        guard lastX != nil else { extremeX = point.x; return false }

        let travel = point.x - extremeX
        if abs(travel) >= Self.minTravel {
            let newDirection: CGFloat = travel > 0 ? 1 : -1
            if direction != 0, newDirection != direction { reversals.append(t) }
            direction = newDirection
            extremeX = point.x
        } else if direction != 0, (point.x - extremeX) * direction > 0 {
            extremeX = point.x // still moving the same way: track the far edge
        }
        return reversals.count >= Self.reversalsNeeded
    }

    public mutating func reset() {
        lastX = nil
        direction = 0
        reversals.removeAll()
    }
}
