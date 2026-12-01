import CoreGraphics
import Foundation

/// Each paw landing bumps the head down a little; how much each paw still bumps goes to
/// `frame.landBump` (the paws layer drops that shoulder by it).
struct LandBumpLayer: AnimationLayer {
    private var landBump: [Paw: Spring] = [.left: Spring(value: 0, halfLife: 0.07), .right: Spring(value: 0, halfLife: 0.07)]

    mutating func pawLanded(_ landing: PawLanding, _ ctx: inout AnimationContext) {
        landBump[landing.paw]?.value = 1
    }

    mutating func apply(_ frame: inout AnimationFrame, _ ctx: inout AnimationContext) {
        var bumpTotal: CGFloat = 0
        for paw in Paw.allCases {
            var b = landBump[paw]!
            b.target = 0
            b.step(ctx.dt)
            landBump[paw] = b
            bumpTotal += b.value
            frame.landBump[paw] = b.value
        }
        frame.pose.headOffset.dy += 0.35 * min(bumpTotal, 1) * ctx.motion
    }
}
