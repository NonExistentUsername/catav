import CoreGraphics
import Foundation

/// Turns the brain's output into a `Pose` every frame.
///
/// Layers, bottom to top: mode pose (smoothed by springs) → additive keyframed clips →
/// procedural life (breathing, blinks, gaze, purr, tail physics) → paws (typing moves or
/// free springs) solved with two-bone IK.
public struct CatAnimator {
    public let layout: CatLayout
    public var geometry: KeyboardGeometry
    /// Where each mode's pose, procedural life and entry/exit clips come from.
    public let catalog: BehaviorCatalog
    public var reduceMotion = false
    /// ⌥ is held over the cat: ears perk up in anticipation of being picked up.
    public var anticipatingGrab = false
    /// Keys currently shown pressed on the cat's keyboard.
    public private(set) var pressedKeys: [KeyCode] = []
    /// One-shot: keys a paw landed on during the last `step`.
    public private(set) var landedKeys: [KeyCode] = []
    public private(set) var pose: Pose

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

    private struct ActiveClip {
        var clip: Clip
        var start: TimeInterval
        var mirror: Bool
        /// Started by an activity: cleared when a busier mode begins.
        var fromActivity: Bool
    }

    nonisolated(unsafe) private static let smoothedChannels: [WritableKeyPath<Pose, CGFloat>] = Pose.scalarChannels.filter {
        $0 != \Pose.breath && $0 != \Pose.gaze.dx && $0 != \Pose.gaze.dy
    }

    private var arms: [Paw: Arm]
    private var keys: [KeyCode: KeyVisual] = [:]
    private var pendingRelease: Set<KeyCode> = []
    private var clips: [ActiveClip] = []
    private var smooth: [Spring]
    private var gazeSpring = SpringPoint(value: .zero, halfLife: 0.06)
    private var gazeTarget: CGPoint = .zero
    private var lean = Spring(value: 0, halfLife: 0.14)
    private var emaX: CGFloat = 100
    private var headGaze = SpringPoint(value: .zero, halfLife: 0.25)
    private var landBump: [Paw: Spring] = [.left: Spring(value: 0, halfLife: 0.07), .right: Spring(value: 0, halfLife: 0.07)]
    private var nextSleepFlick: TimeInterval = 10
    private var sleepFlickStart: TimeInterval = -.infinity
    private var nextSigh: TimeInterval = 20
    private var sighStart: TimeInterval = -.infinity
    private var leanTarget: CGFloat = 0
    private var reach = Spring(value: 0, halfLife: 0.1)
    private var reachTarget: CGFloat = 0
    private var tail: TailChain
    private var tailFlick = Spring(value: 0, halfLife: 0.12)
    private var now: TimeInterval = 0
    private var mode: Mode = .idle
    /// `mode`'s traits, read when the mode changes.
    private var state: ModeSettings

    private struct ModeSettings {
        let pose: any PoseStrategy
        let lifecycle: AnimationLifecycle
        let smoothing: Smoothing
        let anticipatesGrab: Bool
        let breathing: Breathing
        let earFlicks: Bool
        let blinking: Bool
        let purrTremble: Bool
        let tailSway: CGFloat
        let zzzAfter: TimeInterval?
        let kneadAfter: TimeInterval?
        let freePawHalfLife: CGFloat

        init(_ mode: ResolvedMode) {
            pose = mode[UsesPose.self].strategy
            lifecycle = mode[AnimationLifecycle.self]
            smoothing = mode[Smoothing.self]
            anticipatesGrab = mode[AnticipatesGrab.self].on
            breathing = mode[Breathing.self]
            earFlicks = mode[EarFlicks.self].on
            blinking = mode[Blinking.self].on
            purrTremble = mode[PurrTremble.self].on
            tailSway = mode[TailSway.self].amount
            zzzAfter = mode[Zzz.self].after
            kneadAfter = mode[Kneading.self].after
            freePawHalfLife = mode[FreePaws.self].halfLife
        }
    }
    private var modeSince: TimeInterval = 0
    private var inZone = false
    private var lastTypingAt: TimeInterval = -.infinity
    private var rng = SplitMix64(seed: 0xCA7)
    private var nextBlink: TimeInterval = 1.6
    private var blinkStart: TimeInterval = -.infinity

    public init(layout: CatLayout = .standard, geometry: KeyboardGeometry, catalog: BehaviorCatalog = .standard) {
        self.layout = layout
        self.geometry = geometry
        self.catalog = catalog
        state = ModeSettings(catalog.modes.resolved(.idle))
        let base = Pose(layout: layout)
        pose = base
        smooth = Self.smoothedChannels.map { Spring(value: base[keyPath: $0], halfLife: 0.14) }
        arms = [
            .left: Arm(pos: layout.restPawL, free: SpringPoint(value: layout.restPawL, halfLife: 0.1)),
            .right: Arm(pos: layout.restPawR, free: SpringPoint(value: layout.restPawR, halfLife: 0.1)),
        ]
        tail = TailChain(segments: layout.tailSegments, length: layout.tailSegmentLength)
        for _ in 0..<120 { tail.step(baseAngle: base.tailBase, curl: base.tailCurl, dt: 1.0 / 60) }
        pose.tailAngles = tail.angles
    }

    // MARK: - Step

    public mutating func step(_ out: BrainOutput, dt: TimeInterval, now t: TimeInterval) -> Pose {
        now = t
        landedKeys = []
        let dtf = CGFloat(min(max(dt, 0), 0.1))

        if out.mode != mode { modeChanged(to: out.mode) }
        inZone = out.inZone
        if let a = out.startedActivity { start(a.clip, fromActivity: true) }
        for g in out.gestures { start(g.clip) }
        for c in out.pawCommands { apply(c) }
        updateGazeTarget(out.gaze)
        if let after = state.kneadAfter, t - modeSince > after, !clips.contains(where: { $0.clip.id == .knead }) { start(.knead) }

        // 1. Mode pose, smoothed.
        var (base, freePaws) = basePose()
        if anticipatingGrab, state.anticipatesGrab {
            base.earL -= 0.3; base.earR -= 0.3; base.eyeOpen = max(base.eyeOpen, 1.1); base.pupil = max(base.pupil, 0.7)
        }
        var p = Pose(layout: layout)
        for (i, k) in Self.smoothedChannels.enumerated() {
            let isEye = k == \Pose.eyeOpen || k == \Pose.pupil
            smooth[i].halfLife = isEye ? state.smoothing.eyeHalfLife : state.smoothing.bodyHalfLife
            smooth[i].target = base[keyPath: k]
            smooth[i].step(dtf)
            p[keyPath: k] = smooth[i].value
        }

        // 2. Additive clips.
        clips.removeAll { !$0.clip.loops && t - $0.start > $0.clip.duration }
        var overrides: [Paw: (point: CGPoint, weight: CGFloat)] = [:]
        for c in clips {
            let s = c.clip.sample(at: t - c.start)
            apply(sample: s, mirror: c.mirror, to: &p, overrides: &overrides)
        }

        // 3. Procedural life.
        let motion: CGFloat = reduceMotion ? 0.5 : 1
        var breathAmp: CGFloat = state.breathing.scale * motion
        // An occasional sigh (one deeper breath) and ear flick, when the mode has them.
        if state.breathing.sighs {
            if t >= nextSigh { sighStart = t; nextSigh = t + Double.random(in: 18...26, using: &rng) }
            let sighU = (t - sighStart) / 4.3
            if sighU >= 0, sighU < 1 { breathAmp *= 1 + 0.8 * CGFloat(sin(.pi * sighU)) }
        }
        if state.earFlicks {
            if t >= nextSleepFlick { sleepFlickStart = t; nextSleepFlick = t + Double.random(in: 8...15, using: &rng) }
            let flickU = (t - sleepFlickStart) / 0.25
            if flickU >= 0, flickU < 1 { p.earR += 0.3 * CGFloat(sin(.pi * flickU)) }
        }
        p.breath = breathAmp * sin(2 * .pi * CGFloat(t) / state.breathing.period)
        // Purr is carried by sound and a whisker tremble, never by shaking the whole body
        // (a 24 Hz jitter beats against the display refresh).
        if state.purrTremble { p.whiskers += (reduceMotion ? 0.15 : 0.35) * sin(2 * .pi * 18 * CGFloat(t)) }

        // Eyes dart quickly; the head follows them slowly.
        gazeSpring.target = gazeTarget
        gazeSpring.step(dtf)
        headGaze.target = gazeTarget
        headGaze.step(dtf)
        p.gaze.dx = clamp(p.gaze.dx + gazeSpring.value.x, -1, 1)
        p.gaze.dy = clamp(p.gaze.dy + gazeSpring.value.y, -1, 1)
        p.headTilt += headGaze.value.x * 0.03
        p.headOffset.dx += headGaze.value.x * 0.6
        p.headOffset.dy += headGaze.value.y * 0.8
        var bumpTotal: CGFloat = 0
        for paw in Paw.allCases {
            var b = landBump[paw]!
            b.target = 0
            b.step(dtf)
            landBump[paw] = b
            bumpTotal += b.value
        }
        p.headOffset.dy += 0.35 * min(bumpTotal, 1) * motion

        p.eyeOpen = clamp(p.eyeOpen, 0, 1.3) * blinkFactor(eyes: p.eyeOpen)
        p.eyeSmile = clamp(p.eyeSmile, 0, 1)
        p.pawScale = max(p.pawScale, 0.5)
        p.pupil = clamp(p.pupil, 0, 1)
        p.mouthOpen = clamp(p.mouthOpen, 0, 1)
        p.tongue = clamp(p.tongue, 0, 1)
        p.bodySquash = clamp(p.bodySquash, 0, 1)

        lean.target = t - lastTypingAt < 0.6 ? leanTarget : 0
        lean.step(dtf)
        p.bodyLean += lean.value
        reach.target = t - lastTypingAt < 0.6 ? reachTarget : 0
        reach.step(dtf)
        p.bodyLift += reach.value

        // The head follows the leaning body (which rotates rather than slides).
        p.headOffset.dx += p.bodyLean * 0.55
        p.headTilt += layout.leanAngle(p.bodyLean) * 0.6
        p.headOffset.dy += p.bodyLift + p.bodySquash * 6 - p.breath * 0.6

        tailFlick.step(dtf)
        let sway = state.tailSway * motion * sin(CGFloat(t) / 1.3 * 2)
        let lash = inZone ? 0.22 * motion * sin(2 * .pi * CGFloat(t) / 0.9) : 0
        tail.step(baseAngle: p.tailBase + sway + lash + tailFlick.value, curl: p.tailCurl, dt: dtf)
        p.tailAngles = tail.angles

        p.zzz = state.zzzAfter.map { t - modeSince > $0 } ?? false
        p.coverEyes = clamp(p.coverEyes, 0, 1)

        // 4. Paws.
        for paw in Paw.allCases {
            let shoulder = layout.leaned(layout.shoulder(paw), lean: p.bodyLean) + CGPoint(
                x: 0,
                y: p.bodyLift + p.shoulderLift + p.bodySquash * 8 - p.breath * 0.4 + 0.8 * landBump[paw]!.value * motion)
            var arm = arms[paw]!
            let typing = arm.moving || arm.holding != nil || t < arm.typingUntil
            var hoverTarget: CGFloat = 0
            if arm.moving {
                let u = CGFloat(clamp((t - arm.t0) / arm.dur, 0, 1))
                arm.pos = .lerp(arm.from, arm.to, smoothstep(u)) - CGPoint(x: 0, y: sin(.pi * u) * arm.lift)
                if u >= 1 {
                    arm.moving = false
                    arm.pos = arm.to
                    if let code = arm.pendingCode { land(code, on: &arm) }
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
                var desired = freePaws[paw]!
                if let o = overrides[paw] { desired = .lerp(desired, o.point, clamp(o.weight, 0, 1)) }
                arm.free.target = desired
                arm.free.halfLife = state.freePawHalfLife
                arm.free.step(dtf)
                arm.pos = arm.free.value
            }
            arm.press.target = 0
            arm.press.step(dtf)
            arm.hover.target = hoverTarget
            arm.hover.step(dtf)
            let leg = ForelegSolver.solve(shoulder: shoulder, paw: arm.pos, side: paw, rig: layout.foreleg)
            let pp = PawPose(target: leg.paw, shoulder: shoulder, elbow: leg.elbow, press: arm.press.value)
            if paw == .left { p.pawL = pp } else { p.pawR = pp }
            arms[paw] = arm
        }

        // 5. Key visuals.
        keys = keys.filter { _, v in v.releaseAt.map { t < $0 + 0.5 } ?? true }
        pressedKeys = keys.compactMap { code, v in
            if let r = v.releaseAt { return t <= r + 1e-9 ? code : nil }
            return v.holding || t - v.downAt < 0.4 ? code : nil
        }.sorted()

        pose = p
        return p
    }

    // MARK: - Commands

    private mutating func apply(_ c: PawCommand) {
        switch c {
        case let .press(paw, target, hold, isReturn, code):
            let goal = layout.canvasPoint(keyboardPoint: target, geometry: geometry)
            var arm = arms[paw]!
            lastTypingAt = now
            // The body does the reaching: lean toward where typing is happening, and further
            // when a key is beyond comfortable reach; lean forward for lower rows.
            emaX += 0.3 * (goal.x - emaX)
            let unleaned = layout.shoulder(paw)
            let l0 = unleaned.distance(to: goal)
            let extra = (goal.x < unleaned.x ? -1 : 1) * clamp(l0 - 38, 0, 16)
            leanTarget = clamp(clamp(0.22 * (emaX - 100), -8, 8) + extra, -22, 22)
            reachTarget = clamp((goal.y - 112) * 0.3, 0, 9)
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
            if arm.moving, let prev = arm.pendingCode { land(prev, on: &arm) } // retargeted: still light it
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

    private mutating func land(_ code: KeyCode, on arm: inout Arm) {
        let released = pendingRelease.remove(code) != nil
        keys[code] = KeyVisual(downAt: now, releaseAt: released ? now + 0.05 : nil, holding: arm.holding == code && !released)
        landedKeys.append(code)
        arm.press.value = 1
        arm.landedAt = now
        if let paw = arms.first(where: { $0.value.pendingCode == code || $0.value.currentCode == code })?.key {
            landBump[paw]?.value = 1
        }
        tailFlick.kick(reduceMotion ? 0.8 : 2.2)
    }

    // MARK: - Mode

    private mutating func modeChanged(to new: Mode) {
        let old = state.lifecycle
        mode = new
        state = ModeSettings(catalog.modes.resolved(new))
        modeSince = now
        if state.lifecycle.clearsActivityClipsOnEnter {
            clips.removeAll { $0.fromActivity || $0.clip.id == .knead }
        }
        for id in old.clipsClearedOnExit { clips.removeAll { $0.clip.id == id } }
        if let clip = state.lifecycle.clipOnEnter { start(clip) }
    }

    private func basePose() -> (Pose, [Paw: CGPoint]) {
        state.pose.basePose(PoseContext(layout: layout, now: now, inZone: inZone))
    }

    private mutating func updateGazeTarget(_ g: Gaze) {
        switch g {
        case .keyboard(let u):
            let c = layout.canvasPoint(keyboardPoint: u, geometry: geometry)
            gazeTarget = CGPoint(x: clamp((c.x - 100) / 45, -1, 1), y: clamp((c.y - 62) / 60, -1, 1))
        case .pointer(let pt):
            gazeTarget = CGPoint(x: clamp((pt.x - 100) / 90, -1, 1), y: clamp((pt.y - 62) / 90, -1, 1))
        case .user:
            gazeTarget = .zero
        case .none:
            gazeTarget = CGPoint(x: 0, y: 0.15)
        }
    }

    private mutating func blinkFactor(eyes: CGFloat) -> CGFloat {
        guard state.blinking, eyes > 0.3 else { return 1 }
        if now >= nextBlink, now - blinkStart > 0.2 {
            blinkStart = now
            let double = Double.random(in: 0..<1, using: &rng) < 0.2
            nextBlink = now + (double ? 0.28 : Double.random(in: 2.4...6.6, using: &rng))
        }
        let u = (now - blinkStart) / 0.15
        guard u >= 0, u < 1 else { return 1 }
        return 1 - sin(.pi * CGFloat(u)) * 0.95
    }

    // MARK: - Clips

    /// Starts (or restarts) a clip from the catalog. A clip the catalog doesn't know is ignored.
    private mutating func start(_ id: ClipID, fromActivity: Bool = false) {
        clips.removeAll { $0.clip.id == id }
        guard let spec = catalog.clips[id] else { return }
        let mirror = spec.mirrorsRandomly ? Bool.random(using: &rng) : false
        clips.append(ActiveClip(clip: spec.clip(for: layout), start: now, mirror: mirror, fromActivity: fromActivity))
    }

    private func apply(sample s: ClipSample, mirror: Bool, to p: inout Pose,
                       overrides: inout [Paw: (point: CGPoint, weight: CGFloat)]) {
        let m: CGFloat = mirror ? -1 : 1
        for (ch, v) in s.values {
            switch ch {
            case .bodyLean: p.bodyLean += v * m
            case .bodyLift: p.bodyLift += v
            case .bodySquash: p.bodySquash += v
            case .headX: p.headOffset.dx += v * m
            case .headY: p.headOffset.dy += v
            case .headTilt: p.headTilt += v * m
            case .earL: if mirror { p.earR += v } else { p.earL += v }
            case .earR: if mirror { p.earL += v } else { p.earR += v }
            case .eyeOpen: p.eyeOpen += v
            case .pupil: p.pupil += v
            case .gazeX: p.gaze.dx += v * m
            case .gazeY: p.gaze.dy += v
            case .mouthOpen: p.mouthOpen += v
            case .tongue: p.tongue += v
            case .whiskers: p.whiskers += v
            case .shoulderLift: p.shoulderLift += v
            case .tailBase: p.tailBase += v
            case .tailCurl: p.tailCurl += v
            case .eyeSmile: p.eyeSmile += v
            case .pawScale: p.pawScale += v
            case .pawLWeight, .pawRWeight: break
            }
        }
        func mirrored(_ pt: CGPoint) -> CGPoint { mirror ? CGPoint(x: 200 - pt.x, y: pt.y) : pt }
        if let pt = s.pawL, let w = s.values[.pawLWeight], w > 0 {
            overrides[mirror ? .right : .left] = (mirrored(pt), w)
        }
        if let pt = s.pawR, let w = s.values[.pawRWeight], w > 0 {
            overrides[mirror ? .left : .right] = (mirrored(pt), w)
        }
    }
}
