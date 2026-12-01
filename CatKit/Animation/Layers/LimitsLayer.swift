import CoreGraphics
import Foundation

/// Keeps the face, paw size, body squash and eye cover within their ranges after the layers
/// above have added to them.
struct LimitsLayer: AnimationLayer {
    mutating func apply(_ frame: inout AnimationFrame, _ ctx: inout AnimationContext) {
        frame.pose.eyeSmile = clamp(frame.pose.eyeSmile, 0, 1)
        frame.pose.duck = clamp(frame.pose.duck, 0, 1)
        frame.pose.pawScale = max(frame.pose.pawScale, 0.5)
        frame.pose.pupil = clamp(frame.pose.pupil, 0, 1)
        frame.pose.mouthOpen = clamp(frame.pose.mouthOpen, 0, 1)
        frame.pose.tongue = clamp(frame.pose.tongue, 0, 1)
        frame.pose.bodySquash = clamp(frame.pose.bodySquash, 0, 1)
        frame.pose.coverEyes = clamp(frame.pose.coverEyes, 0, 1)
    }
}
