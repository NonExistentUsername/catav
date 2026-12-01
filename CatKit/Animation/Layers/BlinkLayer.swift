import CoreGraphics
import Foundation

public struct Blinking: Trait, Equatable {
    public let on: Bool
    public init(_ on: Bool) { self.on = on }
    public static var standard: Blinking { Blinking(true) }
}

/// Blinks (sometimes a double blink) while the eyes are open, when the mode blinks; also clamps
/// how wide the eyes open.
struct BlinkLayer: AnimationLayer {
    private var blinking = Blinking.standard
    private var rng = SplitMix64(seed: 0xB11C4)
    private var nextBlink: TimeInterval = 1.6
    private var blinkStart: TimeInterval = -.infinity

    mutating func enter(_ mode: ResolvedMode, from previous: ResolvedMode, _ ctx: inout AnimationContext) {
        blinking = mode[Blinking.self]
    }

    mutating func apply(_ frame: inout AnimationFrame, _ ctx: inout AnimationContext) {
        frame.pose.eyeOpen = clamp(frame.pose.eyeOpen, 0, 1.3) * blinkFactor(eyes: frame.pose.eyeOpen, &ctx)
    }

    private mutating func blinkFactor(eyes: CGFloat, _ ctx: inout AnimationContext) -> CGFloat {
        let now = ctx.now
        guard blinking.on, eyes > 0.3 else { return 1 }
        if now >= nextBlink, now - blinkStart > 0.2 {
            blinkStart = now
            let double = Double.random(in: 0..<1, using: &rng) < 0.2
            nextBlink = now + (double ? 0.28 : Double.random(in: 2.4...6.6, using: &rng))
        }
        let u = (now - blinkStart) / 0.15
        guard u >= 0, u < 1 else { return 1 }
        return 1 - sin(.pi * CGFloat(u)) * 0.95
    }
}
