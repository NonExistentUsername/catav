import QuartzCore

public extension PropID {
    static let fireworks = PropID("fireworks")
}

/// Fireworks in the sky beside and above the cat through the fireworks evening (Dec 31 from 18:00
/// to 00:30; every evening with "Always"). Its fill is the seconds since 18:00 (seconds from
/// midnight + 21600), its variant the evening's seed: the drawing plays the same schedule the brain
/// follows, so the cat glances up at the very bursts it shows.
public struct Fireworks: Prop {
    public init() {}
    public var id: PropID { .fireworks }
    public func state(_ facts: BrainFacts, at t: TimeInterval) -> Double? {
        NewYearClock.evening(facts, at: t).map { $0.seconds - NewYearClock.eveningStart }
    }
    public func variant(_ facts: BrainFacts, at t: TimeInterval) -> Int {
        NewYearClock.evening(facts, at: t).map { Int($0.seed) } ?? 0
    }
    @MainActor public func makeDrawing(_ scene: PropScene) -> any PropDrawing { FireworksDrawing(layout: scene.layout) }
}

/// The approved bursts (sparks flying out with tapering trails, drooping and fading), a rocket
/// streak rising before each, and confetti over everything for the first 15 s of the year.
@MainActor
final class FireworksDrawing: PropDrawing {
    /// One burst's layers, reused from burst to burst.
    @MainActor private final class Slot {
        let group: CALayer
        let trails: [CAShapeLayer]
        let heads: CAShapeLayer
        let tips: CAShapeLayer
        var burst: Burst?
        var angles: [CGFloat] = []
        var reach: [CGFloat] = []

        init(_ c: CGSize) {
            group = LayerKit.group(c)
            trails = FireworksDrawing.segments.map { s in
                let l = LayerKit.shape(c, width: s.width)
                l.fillColor = nil; l.lineCap = .round
                return l
            }
            heads = LayerKit.shape(c)
            heads.lineWidth = 0.25
            tips = LayerKit.shape(c)
            for l in trails { group.addSublayer(l) }
            group.addSublayer(heads)
            group.addSublayer(tips)
            group.isHidden = true
        }
    }

    private struct Piece {
        var x, y, speed, sway, swayRate, phase, rotation, spin, tumble: CGFloat
        var color: Int
        var streamer: Bool
    }

    /// Trail segments along each spark: from, to (fractions of its reach), alpha, width.
    nonisolated static let segments: [(from: CGFloat, to: CGFloat, alpha: CGFloat, width: CGFloat)] =
        [(0.35, 0.6, 0.14, 0.35), (0.6, 0.82, 0.32, 0.55), (0.82, 1.0, 0.7, 0.75)]
    static let rocketTime: Double = 0.7
    static let confettiTime: Double = 15
    static let confettiColors: [UInt32] = [0xF4C02F, 0xE8459A, 0x2DC2B3, 0xFFFFFF, 0xE53B4A, 0x4C6CF2]

    let parts: [PropPart]
    private let sky: CALayer
    private let front: CALayer
    private let rockets: CAShapeLayer
    private let rocketHeads: CAShapeLayer
    private let slots: [Slot]
    private let pieceLayers: [CAShapeLayer]
    private let streamerLayers: [CAShapeLayer]
    private let pieces: [Piece]
    private var seed = -1
    private var night: [Burst] = []

    init(layout: CatLayout) {
        let c = layout.canvas
        sky = LayerKit.group(c)
        front = LayerKit.group(c)
        rockets = LayerKit.shape(c, stroke: RGBA(0xFFD27A, 0.55).cgColor, width: 0.5)
        rockets.fillColor = nil
        rockets.lineDashPattern = [0.6, 0.9]
        rocketHeads = LayerKit.shape(c, fill: RGBA(0xFFF6DA).cgColor)
        rocketHeads.shadowColor = RGBA(0xFFC85A).cgColor
        rocketHeads.shadowOffset = .zero
        rocketHeads.shadowRadius = 1.6
        rocketHeads.shadowOpacity = 0.9
        slots = (0..<6).map { _ in Slot(c) }
        sky.addSublayer(rockets)
        sky.addSublayer(rocketHeads)
        for s in slots { sky.addSublayer(s.group) }

        pieceLayers = Self.confettiColors.map { LayerKit.shape(c, fill: RGBA($0).cgColor, stroke: RGBA(0x1A1420, 0.28).cgColor, width: 0.2) }
        streamerLayers = Self.confettiColors.map {
            let l = LayerKit.shape(c, stroke: RGBA($0).cgColor, width: 0.8)
            l.fillColor = nil; l.lineCap = .round
            return l
        }
        for (p, s) in zip(pieceLayers, streamerLayers) { front.addSublayer(p); front.addSublayer(s) }
        front.isHidden = true
        var rng = SplitMix64(seed: 2031)
        func r(_ range: ClosedRange<Double>) -> CGFloat { CGFloat(Double.random(in: range, using: &rng)) }
        pieces = (0..<46).map { i in
            Piece(x: r(4...196), y: r(-70...(-4)), speed: r(10...16), sway: r(2...4), swayRate: r(1...2),
                  phase: r(0...(2 * .pi)), rotation: r(0...(2 * .pi)), spin: r(-3...3), tumble: r(0...(2 * .pi)),
                  color: Int(r(0...5.999)), streamer: i % 7 == 0)
        }
        parts = [PropPart(anchor: .backdrop, layer: sky), PropPart(anchor: .foreground, layer: front)]
    }

    func apply(_ pose: PropPose) {
        if pose.variant != seed {
            seed = pose.variant
            night = FireworksSchedule.night(seed: UInt64(max(pose.variant, 0)))
            for s in slots { s.burst = nil }
        }
        let s = pose.fill + NewYearClock.eveningStart   // seconds from midnight
        let life = FireworksSchedule.life
        let active = night[FireworksSchedule.firstAfter(s - life, in: night)..<FireworksSchedule.firstAfter(s, in: night)]

        // Keep the slots of bursts still going; give the new ones a free slot.
        for slot in slots where slot.burst.map({ b in !active.contains { $0.time == b.time } }) ?? false { slot.burst = nil }
        for b in active where !slots.contains(where: { $0.burst?.time == b.time }) {
            guard let free = slots.first(where: { $0.burst == nil }) else { break }
            assign(b, to: free)
        }
        for slot in slots {
            guard let b = slot.burst else {
                if !slot.group.isHidden { slot.group.isHidden = true }
                continue
            }
            if slot.group.isHidden { slot.group.isHidden = false }
            update(slot, b, age: s - b.time)
        }
        updateRockets(s)
        let confetti = updateConfetti(s)
        let o = Float(min(1, max(0, pose.shown)) * (1 - pose.leaving))
        if sky.opacity != o { sky.opacity = o }
        if front.opacity != o * confetti { front.opacity = o * confetti }
    }

    private func assign(_ b: Burst, to slot: Slot) {
        slot.burst = b
        var rng = SplitMix64(seed: b.seed)
        slot.angles = (0..<b.sparks).map { i in
            CGFloat(i) / CGFloat(b.sparks) * 2 * .pi + CGFloat(Double.random(in: -0.08...0.08, using: &rng))
        }
        slot.reach = (0..<b.sparks).map { _ in CGFloat(Double.random(in: 0.86...1.0, using: &rng)) }
        let p = FireworksSchedule.palettes[b.palette % FireworksSchedule.palettes.count]
        for (l, seg) in zip(slot.trails, Self.segments) { l.strokeColor = RGBA(p.trail, seg.alpha).cgColor }
        slot.heads.fillColor = RGBA(p.head).cgColor
        slot.heads.strokeColor = RGBA(p.trail, 0.6).cgColor
        slot.tips.fillColor = RGBA(p.tip, 0.9).cgColor
    }

    /// The approved burst at `age` seconds: sparks fly out fast, droop, and fade from 55 % of its life.
    private func update(_ slot: Slot, _ b: Burst, age: Double) {
        let u = CGFloat(min(max(age / FireworksSchedule.life, 0), 1))
        let R = b.radius, o = b.center
        let reach = R * (1 - pow(1 - min(u * 1.6, 1), 3))
        let droop = 5 * u * u
        func point(_ a: CGFloat, _ r: CGFloat) -> CGPoint {
            CGPoint(x: o.x + cos(a) * r, y: o.y + sin(a) * r + droop * (r / R) * (r / R))
        }
        let trails = Self.segments.map { _ in CGMutablePath() }
        let heads = CGMutablePath(), tips = CGMutablePath()
        for (i, a) in slot.angles.enumerated() {
            let r = reach * slot.reach[i]
            for (k, seg) in Self.segments.enumerated() {
                trails[k].move(to: point(a, r * seg.from))
                trails[k].addQuadCurve(to: point(a, r * seg.to), control: point(a, r * (seg.from + seg.to) / 2))
            }
            let h = point(a, r)
            heads.addEllipse(in: CGRect(x: h.x - 0.75, y: h.y - 0.75, width: 1.5, height: 1.5))
            if i % 2 == 0 {
                let tp = point(a + 0.06, r * 1.1)
                tips.addEllipse(in: CGRect(x: tp.x - 0.42, y: tp.y - 0.42, width: 0.84, height: 0.84))
            }
        }
        for (l, p) in zip(slot.trails, trails) { l.path = p }
        slot.heads.path = heads
        slot.tips.path = tips
        slot.group.opacity = Float(1 - max(0, u - 0.55) / 0.45)
    }

    /// A streak rising for the last 0.7 s before each burst, from below the cat's shoulders.
    private func updateRockets(_ s: Double) {
        let rising = night[FireworksSchedule.firstAfter(s, in: night)...].prefix(while: { $0.time <= s + Self.rocketTime })
        if rising.isEmpty, rockets.path == nil { return }   // most of the evening: nothing to touch
        let path = CGMutablePath(), heads = CGMutablePath()
        for b in rising {
            let p = CGFloat(1 - (b.time - s) / Self.rocketTime)
            let e = 1 - (1 - p) * (1 - p)
            let start = CGPoint(x: b.center.x + (b.right ? 5 : -5), y: 104)
            let head = CGPoint(x: start.x + (b.center.x - start.x) * e, y: start.y + (b.center.y - start.y) * e)
            let tail = CGPoint(x: head.x + (start.x - head.x) * 0.35, y: head.y + (start.y - head.y) * 0.35)
            path.move(to: tail)
            path.addLine(to: head)
            heads.addEllipse(in: CGRect(x: head.x - 0.8, y: head.y - 0.8, width: 1.6, height: 1.6))
        }
        if path.isEmpty {
            if rockets.path != nil { rockets.path = nil; rocketHeads.path = nil }
        } else {
            rockets.path = path
            rocketHeads.path = heads
        }
    }

    /// Confetti for the first 15 s of the year, tumbling down over everything, fading out at the end.
    /// Returns its opacity.
    private func updateConfetti(_ s: Double) -> Float {
        guard s >= 0, s < Self.confettiTime else {
            if !front.isHidden { front.isHidden = true }
            return 0
        }
        front.isHidden = false
        let t = CGFloat(s)
        let piecePaths = Self.confettiColors.map { _ in CGMutablePath() }
        let streamerPaths = Self.confettiColors.map { _ in CGMutablePath() }
        for p in pieces {
            let y = p.y + p.speed * t
            guard y > -10, y < 182 else { continue }
            let x = p.x + p.sway * sin(t * p.swayRate + p.phase)
            var tr = CGAffineTransform(translationX: x, y: y).rotated(by: p.rotation + p.spin * t)
            if p.streamer {
                let w = CGMutablePath()
                w.move(to: .zero)
                w.addCurve(to: CGPoint(x: 0, y: 7.5), control1: CGPoint(x: 2.2, y: 1.8), control2: CGPoint(x: -2.2, y: 5.4))
                streamerPaths[p.color].addPath(w, transform: tr)
            } else {
                let tumble = max(0.25, abs(cos(p.tumble + 2.4 * t)))
                piecePaths[p.color].addPath(CGPath(rect: CGRect(x: -0.75 * tumble, y: -1.4, width: 1.5 * tumble, height: 2.8), transform: &tr))
            }
        }
        for (l, p) in zip(pieceLayers, piecePaths) { l.path = p }
        for (l, p) in zip(streamerLayers, streamerPaths) { l.path = p }
        return Float(1 - max(0, (s - 12) / 3))
    }
}
