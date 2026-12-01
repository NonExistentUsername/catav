import CoreGraphics
import Foundation

/// Kneading starts this long after the mode begins; `nil` = never.
public struct Kneading: Trait, Equatable {
    public let after: TimeInterval?
    public init(after: TimeInterval?) { self.after = after }
    public static var standard: Kneading { Kneading(after: nil) }
}

/// Additive keyframed clips: the mode's entry clip, activities, gestures and kneading. Clip paw
/// targets become `frame.pawPulls`.
struct ClipLayer: AnimationLayer {
    private struct ActiveClip {
        var clip: Clip
        var start: TimeInterval
        var mirror: Bool
        /// Started by an activity: cleared when a busier mode begins.
        var fromActivity: Bool
        /// Elapsed time at the last frame, to see which markers playback passed since.
        var lastElapsed: Double = 0
    }

    private let specs: [ClipID: ClipSpec]
    private var clips: [ActiveClip] = []
    private var kneading = Kneading.standard
    private var rng = SplitMix64(seed: 0xC11B5)

    init(clips: [ClipID: ClipSpec]) {
        specs = clips
    }

    mutating func enter(_ mode: ResolvedMode, from previous: ResolvedMode, _ ctx: inout AnimationContext) {
        let lifecycle = mode[AnimationLifecycle.self]
        kneading = mode[Kneading.self]
        if lifecycle.clearsActivityClipsOnEnter {
            cut(&ctx) { $0.fromActivity || $0.clip.id == .knead }
        }
        for id in previous[AnimationLifecycle.self].clipsClearedOnExit { cut(&ctx) { $0.clip.id == id } }
        if let clip = lifecycle.clipOnEnter { start(clip, &ctx) }
    }

    mutating func receive(_ output: BrainOutput, _ ctx: inout AnimationContext) {
        if let a = output.startedActivity { start(a.clip, fromActivity: true, &ctx) }
        for g in output.gestures { start(g.clip, &ctx) }
        if let after = kneading.after, ctx.now - ctx.modeSince > after, !clips.contains(where: { $0.clip.id == .knead }) { start(.knead, &ctx) }
    }

    mutating func apply(_ frame: inout AnimationFrame, _ ctx: inout AnimationContext) {
        let t = ctx.now
        for i in clips.indices where !clips[i].clip.loops {
            let from = clips[i].lastElapsed, to = min(t - clips[i].start, clips[i].clip.duration)
            for m in clips[i].clip.markers where m.at > from && m.at <= to { ctx.clipEvents.append(.marker(clips[i].clip.id, m.name)) }
            clips[i].lastElapsed = to
        }
        for c in clips where !c.clip.loops && t - c.start > c.clip.duration { ctx.clipEvents.append(.ended(c.clip.id, cut: false)) }
        clips.removeAll { !$0.clip.loops && t - $0.start > $0.clip.duration }
        for c in clips {
            let s = c.clip.sample(at: t - c.start)
            apply(sample: s, mirror: c.mirror, to: &frame.pose, overrides: &frame.pawPulls)
        }
    }

    /// Starts (or restarts) a clip from the catalog. A clip the catalog doesn't know is ignored.
    private mutating func start(_ id: ClipID, fromActivity: Bool = false, _ ctx: inout AnimationContext) {
        cut(&ctx) { $0.clip.id == id }
        guard let spec = specs[id] else { return }
        let mirror = spec.mirrorsRandomly ? Bool.random(using: &rng) : false
        clips.append(ActiveClip(clip: spec.clip(for: ctx.layout), start: ctx.now, mirror: mirror, fromActivity: fromActivity))
        ctx.clipEvents.append(.started(id))
    }

    /// Removes the clips matching `isCut` before they finish, reporting each as cut.
    private mutating func cut(_ ctx: inout AnimationContext, where isCut: (ActiveClip) -> Bool) {
        for c in clips where isCut(c) { ctx.clipEvents.append(.ended(c.clip.id, cut: true)) }
        clips.removeAll(where: isCut)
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
            case .duck: p.duck += v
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
