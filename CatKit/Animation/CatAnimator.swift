import CoreGraphics
import Foundation

/// Turns the brain's output into a `Pose` every frame.
///
/// Layers, bottom to top: mood pose (smoothed by springs) → additive keyframed clips →
/// procedural life (breathing, blinks, gaze, purr, tail physics) → paws (typing moves or
/// free springs) solved with two-bone IK.
public struct CatAnimator {
    public let layout: CatLayout
    public var geometry: KeyboardGeometry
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
    }

    nonisolated(unsafe) private static let smoothedChannels: [WritableKeyPath<Pose, CGFloat>] = Pose.scalarChannels.filter {
        $0 != \Pose.breath && $0 != \Pose.purr && $0 != \Pose.gaze.dx && $0 != \Pose.gaze.dy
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
    private var mood: CatMood = .idle
    private var moodSince: TimeInterval = 0
    private var inZone = false
    private var lastTypingAt: TimeInterval = -.infinity
    private var rng = SplitMix64(seed: 0xCA7)
    private var nextBlink: TimeInterval = 1.6
    private var blinkStart: TimeInterval = -.infinity

    public init(layout: CatLayout = .standard, geometry: KeyboardGeometry) {
        self.layout = layout
        self.geometry = geometry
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

        if out.mood != mood { moodChanged(to: out.mood) }
        inZone = out.inZone
        if let a = out.startedAction { start(.idle(a)) }
        for r in out.reactions { start(clipID(for: r)) }
        for c in out.pawCommands { apply(c) }
        updateGazeTarget(out.gaze)
        if mood == .petting, t - moodSince > 2.5, !clips.contains(where: { $0.clip.id == .knead }) { start(.knead) }

        // 1. Mood pose, smoothed.
        var (base, freePaws) = basePose()
        if anticipatingGrab, mood != .asleep, mood != .dragged {
            base.earL -= 0.3; base.earR -= 0.3; base.eyeOpen = max(base.eyeOpen, 1.1); base.pupil = max(base.pupil, 0.7)
        }
        var p = Pose(layout: layout)
        let asleep = mood == .asleep
        for (i, k) in Self.smoothedChannels.enumerated() {
            let isEye = k == \Pose.eyeOpen || k == \Pose.pupil
            smooth[i].halfLife = isEye ? (asleep ? 0.25 : 0.07) : (asleep ? 0.35 : 0.14)
            smooth[i].target = base[keyPath: k]
            smooth[i].step(dtf)
            p[keyPath: k] = smooth[i].value
        }

        // 2. Additive clips.
        clips.removeAll { !$0.clip.loops && t - $0.start > $0.clip.duration }
        var overrides: [Paw: (point: CGPoint, weight: CGFloat)] = [:]
        var pawStates: [Paw: PawState] = [:]
        for c in clips {
            let s = c.clip.sample(at: t - c.start)
            apply(sample: s, mirror: c.mirror, to: &p, overrides: &overrides)
            let right: Paw = c.mirror ? .left : .right
            if (s.values[.pawRWeight] ?? 0) > 0.5 {
                if c.clip.id == .idle(.wave) { pawStates[right] = .pads }
                if c.clip.id == .idle(.groom) { pawStates[right] = .groom }
            }
        }
        switch mood {
        case .coveringEyes: pawStates = [.left: .pads, .right: .pads]
        case .dragged: pawStates = [.left: .curled, .right: .curled]
        default: break
        }

        // 3. Procedural life.
        let motion: CGFloat = reduceMotion ? 0.5 : 1
        var breathAmp: CGFloat = (asleep ? 1.25 : 1) * motion * (mood == .petting ? 1.3 : 1)
        // Asleep: an occasional sigh (one deeper breath) and an ear flick.
        if asleep {
            if t >= nextSigh { sighStart = t; nextSigh = t + Double.random(in: 18...26, using: &rng) }
            if t >= nextSleepFlick { sleepFlickStart = t; nextSleepFlick = t + Double.random(in: 8...15, using: &rng) }
            let sighU = (t - sighStart) / 4.3
            if sighU >= 0, sighU < 1 { breathAmp *= 1 + 0.8 * CGFloat(sin(.pi * sighU)) }
            let flickU = (t - sleepFlickStart) / 0.25
            if flickU >= 0, flickU < 1 { p.earR += 0.3 * CGFloat(sin(.pi * flickU)) }
        }
        p.breath = breathAmp * sin(2 * .pi * CGFloat(t) / (asleep ? 4.3 : 3.0))
        // Purr is carried by sound and a whisker tremble, never by shaking the whole body
        // (a 24 Hz jitter beats against the display refresh).
        p.purr = 0
        if mood == .petting { p.whiskers += (reduceMotion ? 0.15 : 0.35) * sin(2 * .pi * 18 * CGFloat(t)) }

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
        p.sleepBlend = clamp(p.sleepBlend, 0, 1)
        p.yawn = clamp(p.yawn, 0, 1)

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
        let sway = (asleep ? 0.04 : 0.11) * motion * sin(CGFloat(t) / 1.3 * 2)
        let lash = inZone ? 0.22 * motion * sin(2 * .pi * CGFloat(t) / 0.9) : 0
        tail.step(baseAngle: p.tailBase + sway + lash + tailFlick.value, curl: p.tailCurl, dt: dtf)
        p.tailAngles = tail.angles

        p.zzz = asleep && t - moodSince > 1.2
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
                arm.free.halfLife = asleep ? 0.25 : 0.1
                arm.free.step(dtf)
                arm.pos = arm.free.value
            }
            arm.press.target = 0
            arm.press.step(dtf)
            arm.hover.target = hoverTarget
            arm.hover.step(dtf)
            let leg = ForelegSolver.solve(shoulder: shoulder, paw: arm.pos, side: paw, rig: layout.foreleg)
            let state = pawStates[paw] ?? (typing && arm.hover.value > 0.35 ? .curled : .flat)
            let pp = PawPose(target: leg.paw, shoulder: shoulder, elbow: leg.elbow, wrist: leg.wrist,
                             press: arm.press.value, state: state, lift: clamp(arm.hover.value, 0, 1))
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

    // MARK: - Mood

    private mutating func moodChanged(to new: CatMood) {
        let old = mood
        mood = new
        moodSince = now
        switch new {
        case .typing, .coveringEyes, .dragged, .asleep, .breakNudge:
            clips.removeAll { if case .idle = $0.clip.id { return true }; return $0.clip.id == .knead }
        default: break
        }
        if old == .petting { clips.removeAll { $0.clip.id == .knead } }
        if new == .asleep { start(.settleToSleep) }
        if new == .breakNudge { start(.bigStretch) }
    }

    private func basePose() -> (Pose, [Paw: CGPoint]) {
        var b = Pose(layout: layout)
        var paws: [Paw: CGPoint] = [.left: layout.restPawL, .right: layout.restPawR]
        switch mood {
        case .typing:
            b.earL = -0.08; b.earR = -0.08; b.pupil = 0.4; b.headOffset.dy = 1
            if inZone { b.earL = -0.2; b.earR = -0.2; b.pupil = 0.18; b.whiskers = -0.1; b.lidTilt = -0.08; b.eyeOpen = 0.9 }
        case .idle:
            break
        case .drowsy:
            b.eyeOpen = 0.55; b.lidTilt = 0.18; b.headOffset.dy = 2.5; b.earL = 0.15; b.earR = 0.15; b.pupil = 0.55
        case .asleep:
            b.eyeOpen = 0; b.headOffset.dy = 13; b.headTilt = -0.12; b.bodySquash = 0.3; b.bodyLift = 2
            b.earL = 0.32; b.earR = 0.28; b.tailBase = -0.55; b.tailCurl = 0.7; b.pupil = 0.6; b.tailTuck = 1
            b.sleepBlend = 1
            // Paws drawn together under the chin (today's (95,109.5)/(105,110.5) on the standard layout).
            paws = [.left: layout.restPawL + CGPoint(x: 6, y: -1), .right: layout.restPawR + CGPoint(x: -6, y: 0)]
        case .petting:
            b.eyeOpen = 0.3; b.eyeSmile = 0.8; b.earL = 0.12; b.earR = 0.12; b.pupil = 0.7; b.headTilt = 0.08
        case .coveringEyes:
            b.eyeOpen = 0; b.headOffset.dy = 5; b.shoulderLift = -8; b.coverEyes = 1; b.earL = 0.38; b.earR = 0.38
            b.whiskers = 0.2; b.pawScale = 1.25
            // A small shy fidget so the pose isn't frozen.
            b.headTilt = 0.03 * CGFloat(sin(2 * .pi * now / 5))
            paws = [.left: layout.eyeL + CGPoint(x: 1, y: 5), .right: layout.eyeR + CGPoint(x: -1, y: 5)]
        case .breakNudge:
            b.eyeOpen = 1.12; b.pupil = 0.85; b.earL = -0.15; b.earR = -0.15
        case .dragged:
            b.eyeOpen = 1.2; b.pupil = 0.95; b.earL = 0.35; b.earR = 0.35; b.bodyLift = -3
            b.tailBase = 1.45; b.tailCurl = 0.3; b.whiskers = 0.2
            paws = [.left: layout.shoulderL + CGPoint(x: -3, y: 24), .right: layout.shoulderR + CGPoint(x: 3, y: 24)]
        }
        return (b, paws)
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
        guard mood != .asleep, mood != .coveringEyes, eyes > 0.3 else { return 1 }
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

    private mutating func start(_ id: ClipID) {
        clips.removeAll { $0.clip.id == id }
        let mirror: Bool
        switch id {
        case .idle(.earTwitch), .idle(.sitShift), .idle(.lookAround): mirror = Bool.random(using: &rng)
        default: mirror = false
        }
        clips.append(ActiveClip(clip: .make(id, layout: layout), start: now, mirror: mirror))
    }

    private func clipID(for r: Reaction) -> ClipID {
        switch r {
        case .startle: .startle
        case .gentleWake: .gentleWake
        case .enterTap: .enterTap
        case .earsFlat: .earsFlat
        case .landing: .landing
        }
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
            case .lidTilt: p.lidTilt += v
            case .eyeSmile: p.eyeSmile += v
            case .pawScale: p.pawScale += v
            case .yawn: p.yawn += v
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
