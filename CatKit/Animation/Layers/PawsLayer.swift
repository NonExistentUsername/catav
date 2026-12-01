import CoreGraphics
import Foundation

/// How fast a paw that isn't typing follows its resting position.
public struct FreePaws: Trait, Equatable {
    public let halfLife: CGFloat
    public init(halfLife: CGFloat) { self.halfLife = halfLife }
    public static var standard: FreePaws { FreePaws(halfLife: 0.1) }
}

/// The paws: typing moves to keys (each landing goes to `ctx.landings`), or free springs toward
/// `frame.restPaws` pulled by clips, solved with two-bone IK; and which keys show pressed.
struct PawsLayer: AnimationLayer {
    private struct Arm {
        var pos: CGPoint
        var from: CGPoint = .zero
        var to: CGPoint = .zero
        var t0: TimeInterval = 0
        var dur: TimeInterval = 0.07
        var lift: CGFloat = 0
        var moving = false
        var pendingCode: KeyCode?
        var currentCode: KeyCode?
        var typingUntil: TimeInterval = -.infinity
        var holding: KeyCode?
        var free: SpringPoint
        var press = Spring(value: 0, halfLife: 0.05)
        var tremble: CGFloat = 0
        /// Between taps the paw rises off the key, toes curled (0 = down, 1 = hovering).
        var hover = Spring(value: 0, halfLife: 0.06)
        var landedAt: TimeInterval = -.infinity
    }

    private struct KeyVisual {
        var downAt: TimeInterval
        var releaseAt: TimeInterval?
        var holding: Bool
    }

    private var arms: [Paw: Arm]
    private var keys: [KeyCode: KeyVisual] = [:]
    private var pendingRelease: Set<KeyCode> = []
    /// Keys a paw landed on this frame.
    private var landedKeys: [KeyCode] = []
    private var freePaws = FreePaws.standard

    init(layout: CatLayout) {
        arms = [
            .left: Arm(pos: layout.restPawL, free: SpringPoint(value: layout.restPawL, halfLife: 0.1)),
            .right: Arm(pos: layout.restPawR, free: SpringPoint(value: layout.restPawR, halfLife: 0.1)),
        ]
    }

    mutating func enter(_ mode: ResolvedMode, from previous: ResolvedMode, _ ctx: inout AnimationContext) {
        freePaws = mode[FreePaws.self]
    }

    mutating func receive(_ output: BrainOutput, _ ctx: inout AnimationContext) {
        landedKeys = []
        for c in output.pawCommands { handle(c, &ctx) }
    }

    mutating func apply(_ frame: inout AnimationFrame, _ ctx: inout AnimationContext) {
        let t = ctx.now
        let dtf = ctx.dt
        let motion = ctx.motion
        var p = frame.pose
        for paw in Paw.allCases {
            let shoulder = ctx.layout.leaned(ctx.layout.shoulder(paw), lean: p.bodyLean) + CGPoint(
                x: 0,
                y: p.bodyLift + p.shoulderLift + p.bodySquash * 8 - p.breath * 0.4 + 0.8 * frame.landBump[paw] * motion)
            var arm = arms[paw]!
            let typing = arm.moving || arm.holding != nil || t < arm.typingUntil
            var hoverTarget: CGFloat = 0
            if arm.moving {
                let u = CGFloat(clamp((t - arm.t0) / arm.dur, 0, 1))
                arm.pos = .lerp(arm.from, arm.to, smoothstep(u)) - CGPoint(x: 0, y: sin(.pi * u) * arm.lift)
                if u >= 1 {
                    arm.moving = false
                    arm.pos = arm.to
                    if let code = arm.pendingCode { land(code, paw: paw, on: &arm, &ctx) }
                    arm.pendingCode = nil
                }
                arm.free.value = arm.pos
            } else if typing {
                // Down on the key for a beat, then lifted (toes curled) until the next tap. A held
                // key keeps the paw down.
                hoverTarget = arm.holding == nil && t - arm.landedAt > 0.06 ? 1 : 0
                arm.tremble *= CGFloat(exp(-Double(dtf) * 14))
                arm.pos = arm.to + CGPoint(x: 0, y: sin(CGFloat(t) * 90) * arm.tremble * 0.8 - 6 * arm.hover.value)
                arm.free.value = arm.pos
            } else {
                var desired = frame.restPaws[paw] ?? (paw == .left ? ctx.layout.restPawL : ctx.layout.restPawR)
                if let o = frame.pawPulls[paw] { desired = .lerp(desired, o.point, clamp(o.weight, 0, 1)) }
                arm.free.target = desired
                arm.free.halfLife = freePaws.halfLife
                arm.free.step(dtf)
                arm.pos = arm.free.value
            }
            arm.press.target = 0
            arm.press.step(dtf)
            arm.hover.target = hoverTarget
            arm.hover.step(dtf)
            let leg = ForelegSolver.solve(shoulder: shoulder, paw: arm.pos, side: paw, rig: ctx.layout.foreleg)
            let pp = PawPose(target: leg.paw, shoulder: shoulder, elbow: leg.elbow, press: arm.press.value)
            if paw == .left { p.pawL = pp } else { p.pawR = pp }
            arms[paw] = arm
        }
        frame.pose = p

        // Key visuals.
        keys = keys.filter { _, v in v.releaseAt.map { t < $0 + 0.5 } ?? true }
        frame.pressedKeys = keys.compactMap { code, v in
            if let r = v.releaseAt { return t <= r + 1e-9 ? code : nil }
            return v.holding || t - v.downAt < 0.4 ? code : nil
        }.sorted()
        frame.landedKeys = landedKeys
    }

    private mutating func handle(_ c: PawCommand, _ ctx: inout AnimationContext) {
        let now = ctx.now
        switch c {
        case let .press(paw, target, hold, isReturn, code):
            let goal = ctx.layout.canvasPoint(keyboardPoint: target, geometry: ctx.geometry)
            var arm = arms[paw]!
            if arm.currentCode == code, !arm.moving, var kv = keys[code], kv.releaseAt == nil || hold {
                // Key repeat: the paw stays on the key and trembles; the key stays lit.
                kv.downAt = now
                kv.releaseAt = nil
                keys[code] = kv
                arm.tremble = 1
                arm.typingUntil = now + 0.35
                arms[paw] = arm
                return
            }
            if arm.moving, let prev = arm.pendingCode { land(prev, paw: paw, on: &arm, &ctx) } // retargeted: still light it
            arm.from = arm.pos
            arm.to = goal
            arm.t0 = now
            let dist = arm.from.distance(to: goal)
            arm.dur = 0.05 + Double(clamp(dist / 60, 0, 1)) * 0.04
            arm.lift = isReturn ? 9 : clamp(3.5 + dist * 0.06, 3.5, 7)
            arm.moving = true
            arm.pendingCode = code
            arm.currentCode = code
            if hold { arm.holding = code }
            arm.typingUntil = now + arm.dur + 0.35
            arms[paw] = arm
        case let .release(paw, code):
            var arm = arms[paw]!
            if arm.holding == code {
                arm.holding = nil
                arm.typingUntil = now + 0.25
            }
            arms[paw] = arm
            if var kv = keys[code], kv.releaseAt == nil {
                kv.releaseAt = max(now, kv.downAt + 0.05)
                kv.holding = false
                keys[code] = kv
            } else if keys[code] == nil {
                pendingRelease.insert(code)
            }
        }
    }

    private mutating func land(_ code: KeyCode, paw: Paw, on arm: inout Arm, _ ctx: inout AnimationContext) {
        let now = ctx.now
        let released = pendingRelease.remove(code) != nil
        keys[code] = KeyVisual(downAt: now, releaseAt: released ? now + 0.05 : nil, holding: arm.holding == code && !released)
        landedKeys.append(code)
        arm.press.value = 1
        arm.landedAt = now
        ctx.landings.append(PawLanding(paw: paw, code: code))
    }
}
