import CoreGraphics
import Foundation

/// The breathing cycle; `sighs` adds an occasional deeper breath.
public struct Breathing: Trait, Equatable {
    public var scale: CGFloat
    public var period: CGFloat
    public var sighs: Bool
    public init(scale: CGFloat = 1, period: CGFloat = 3.0, sighs: Bool = false) {
        self.scale = scale
        self.period = period
        self.sighs = sighs
    }
    public static var standard: Breathing { Breathing() }
}

/// Breathing, with an occasional sigh (one deeper breath) when the mode has them.
struct BreathingLayer: AnimationLayer {
    private var breathing = Breathing.standard
    private var rng = SplitMix64(seed: 0xB4EA7)
    private var nextSigh: TimeInterval = 20
    private var sighStart: TimeInterval = -.infinity

    mutating func enter(_ mode: ResolvedMode, from previous: ResolvedMode, _ ctx: inout AnimationContext) {
        breathing = mode[Breathing.self]
    }

    mutating func apply(_ frame: inout AnimationFrame, _ ctx: inout AnimationContext) {
        let t = ctx.now
        var breathAmp: CGFloat = breathing.scale * ctx.motion
        if breathing.sighs {
            if t >= nextSigh { sighStart = t; nextSigh = t + Double.random(in: 18...26, using: &rng) }
            let sighU = (t - sighStart) / 4.3
            if sighU >= 0, sighU < 1 { breathAmp *= 1 + 0.8 * CGFloat(sin(.pi * sighU)) }
        }
        frame.pose.breath = breathAmp * sin(2 * .pi * CGFloat(t) / breathing.period)
    }
}
