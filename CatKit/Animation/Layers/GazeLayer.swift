import CoreGraphics
import Foundation

/// Where the cat looks: the eyes dart quickly; the head follows them slowly.
struct GazeLayer: AnimationLayer {
    private var gazeSpring = SpringPoint(value: .zero, halfLife: 0.06)
    private var gazeTarget: CGPoint = .zero
    private var headGaze = SpringPoint(value: .zero, halfLife: 0.25)

    mutating func receive(_ output: BrainOutput, _ ctx: inout AnimationContext) {
        switch output.gaze {
        case .keyboard(let u):
            let c = ctx.layout.canvasPoint(keyboardPoint: u, geometry: ctx.geometry)
            gazeTarget = CGPoint(x: clamp((c.x - 100) / 45, -1, 1), y: clamp((c.y - 62) / 60, -1, 1))
        case .pointer(let pt):
            gazeTarget = CGPoint(x: clamp((pt.x - 100) / 90, -1, 1), y: clamp((pt.y - 62) / 90, -1, 1))
        case .user:
            gazeTarget = .zero
        case .none:
            gazeTarget = CGPoint(x: 0, y: 0.15)
        }
    }

    mutating func apply(_ frame: inout AnimationFrame, _ ctx: inout AnimationContext) {
        gazeSpring.target = gazeTarget
        gazeSpring.step(ctx.dt)
        headGaze.target = gazeTarget
        headGaze.step(ctx.dt)
        frame.pose.gaze.dx = clamp(frame.pose.gaze.dx + gazeSpring.value.x, -1, 1)
        frame.pose.gaze.dy = clamp(frame.pose.gaze.dy + gazeSpring.value.y, -1, 1)
        frame.pose.headTilt += headGaze.value.x * 0.03
        frame.pose.headOffset.dx += headGaze.value.x * 0.6
        frame.pose.headOffset.dy += headGaze.value.y * 0.8
    }
}
