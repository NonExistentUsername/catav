import CoreGraphics
import Foundation

/// An occasional ear flick.
public struct EarFlicks: Trait, Equatable {
    public let on: Bool
    public init(_ on: Bool) { self.on = on }
    public static var standard: EarFlicks { EarFlicks(false) }
}

/// An occasional flick of the right ear, when the mode has them.
struct EarFlickLayer: AnimationLayer {
    private var earFlicks = EarFlicks.standard
    private var rng = SplitMix64(seed: 0xEA4F1)
    private var nextSleepFlick: TimeInterval = 10
    private var sleepFlickStart: TimeInterval = -.infinity

    mutating func enter(_ mode: ResolvedMode, from previous: ResolvedMode, _ ctx: inout AnimationContext) {
        earFlicks = mode[EarFlicks.self]
    }

    mutating func apply(_ frame: inout AnimationFrame, _ ctx: inout AnimationContext) {
        let t = ctx.now
        if earFlicks.on {
            if t >= nextSleepFlick { sleepFlickStart = t; nextSleepFlick = t + Double.random(in: 8...15, using: &rng) }
            let flickU = (t - sleepFlickStart) / 0.25
            if flickU >= 0, flickU < 1 { frame.pose.earR += 0.3 * CGFloat(sin(.pi * flickU)) }
        }
    }
}
