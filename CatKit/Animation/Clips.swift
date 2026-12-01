import CoreGraphics
import Foundation

/// A channel a clip can push. Values are *additive* deltas on top of the mode pose,
/// except `pawLWeight`/`pawRWeight`, which blend the paw toward the key's paw point.
public enum PoseChannel: Hashable, Sendable {
    case bodyLean, bodyLift, bodySquash, headX, headY, headTilt, earL, earR
    case eyeOpen, pupil, gazeX, gazeY, mouthOpen, tongue, whiskers, shoulderLift
    case tailBase, tailCurl, pawLWeight, pawRWeight, eyeSmile, pawScale
    /// Ducking behind the keyboard (`Pose.duck`).
    case duck
}

public struct ClipKey: Sendable, Equatable {
    public var t: Double
    public var values: [PoseChannel: CGFloat]
    public var pawL: CGPoint?
    public var pawR: CGPoint?

    public init(_ t: Double, _ values: [PoseChannel: CGFloat] = [:], pawL: CGPoint? = nil, pawR: CGPoint? = nil) {
        self.t = t
        self.values = values
        self.pawL = pawL
        self.pawR = pawR
    }
}

/// Names a clip in the catalog's clip library.
public struct ClipID: Hashable, Sendable, CustomStringConvertible {
    public let name: String
    public init(_ name: String) { self.name = name }
    public var description: String { name }
}

public struct ClipSample: Sendable {
    public var values: [PoseChannel: CGFloat] = [:]
    public var pawL: CGPoint?
    public var pawR: CGPoint?
}

/// A named moment in a clip, in seconds from its start. Layers hear it as a `ClipEvent.marker`.
public struct ClipMarker: Sendable, Equatable {
    public let name: String
    public let at: Double
    public init(name: String, at: Double) { self.name = name; self.at = at }
}

/// Keyframed motion with smooth (ease-in-out) interpolation between keys.
public struct Clip: Sendable, Equatable {
    /// Set by the `ClipSpec` that builds it.
    public internal(set) var id = ClipID("")
    public let duration: Double
    public let keys: [ClipKey]
    public let loops: Bool
    /// Named moments; they fire as events on non-looping clips only.
    public let markers: [ClipMarker]

    public init(duration: Double, keys: [ClipKey], loops: Bool = false, markers: [ClipMarker] = []) {
        self.markers = markers
        self.duration = duration
        self.keys = keys
        self.loops = loops
    }

    public func sample(at time: Double) -> ClipSample {
        var t = time
        if loops { t = t.truncatingRemainder(dividingBy: duration) }
        t = min(max(t, 0), duration)
        guard let nextIndex = keys.firstIndex(where: { $0.t >= t }) else { return sample(of: keys.last!) }
        if nextIndex == 0 { return sample(of: keys[0]) }
        let a = keys[nextIndex - 1], b = keys[nextIndex]
        let u = smoothstep(CGFloat((t - a.t) / max(b.t - a.t, 1e-9)))
        var out = ClipSample()
        for ch in Set(a.values.keys).union(b.values.keys) {
            out.values[ch] = CatKit.lerp(a.values[ch] ?? 0, b.values[ch] ?? 0, u)
        }
        out.pawL = blend(point(\.pawL, before: nextIndex - 1), point(\.pawL, after: nextIndex), u)
        out.pawR = blend(point(\.pawR, before: nextIndex - 1), point(\.pawR, after: nextIndex), u)
        return out
    }

    private func sample(of k: ClipKey) -> ClipSample { ClipSample(values: k.values, pawL: k.pawL, pawR: k.pawR) }

    private func point(_ kp: KeyPath<ClipKey, CGPoint?>, before i: Int) -> CGPoint? {
        var j = i
        while j >= 0 { if let p = keys[j][keyPath: kp] { return p }; j -= 1 }
        return nil
    }

    private func point(_ kp: KeyPath<ClipKey, CGPoint?>, after i: Int) -> CGPoint? {
        var j = i
        while j < keys.count { if let p = keys[j][keyPath: kp] { return p }; j += 1 }
        return nil
    }

    private func blend(_ a: CGPoint?, _ b: CGPoint?, _ u: CGFloat) -> CGPoint? {
        switch (a, b) {
        case let (a?, b?): .lerp(a, b, u)
        case let (a?, nil): a
        case let (nil, b?): b
        default: nil
        }
    }

    /// Front paws reach toward the viewer; shared by the stretch activity and the break-nudge stretch.
    static func stretchClip(duration d: Double, thenSlowBlink: Bool = false, _ a: ClipAnchors) -> Clip {
        // Front paws reach toward the viewer, body sinks, eyes squeeze, a tremble at the peak,
        // then a small shake-off rebound.
        let reach: [PoseChannel: CGFloat] = [.pawLWeight: 1, .pawRWeight: 1, .pawScale: 0.15, .bodySquash: 0.28, .bodyLift: 6,
                                             .headY: 7, .mouthOpen: 0.7, .eyeSmile: 0.5, .eyeOpen: -0.6, .earL: 0.4, .earR: 0.4]
        func peak(_ t: Double, _ dx: CGFloat) -> ClipKey {
            ClipKey(t, reach, pawL: a.pawL(78 + dx, 128), pawR: a.pawR(122 - dx, 128))
        }
        var keys: [ClipKey] = [
            ClipKey(0),
            ClipKey(d * 0.12, [.headY: -1, .earL: -0.1, .earR: -0.1]),
            ClipKey(d * 0.38, [.pawLWeight: 1, .pawRWeight: 1, .pawScale: 0.1, .bodySquash: 0.2, .bodyLift: 4, .headY: 5,
                               .mouthOpen: 0.3, .eyeSmile: 0.35, .eyeOpen: -0.4, .earL: 0.3, .earR: 0.3],
                    pawL: a.pawL(80, 124), pawR: a.pawR(120, 124)),
            peak(d * 0.48, 0),
            peak(d * 0.52, 0.5), peak(d * 0.55, -0.5), peak(d * 0.58, 0.5), peak(d * 0.61, -0.5), peak(d * 0.64, 0),
            ClipKey(d * 0.8, [.bodyLift: -2, .headY: -1.5, .earL: -0.1, .earR: -0.1]),
            ClipKey(d),
        ]
        var duration = d
        if thenSlowBlink {
            keys[keys.count - 1] = ClipKey(d, [.eyeOpen: 0.12])
            keys += [ClipKey(d + 1.2, [.eyeOpen: 0.12]), ClipKey(d + 1.7, [.eyeOpen: -0.94, .eyeSmile: 0.3]),
                     ClipKey(d + 2.1, [.eyeOpen: -0.94, .eyeSmile: 0.3]), ClipKey(d + 2.8)]
            duration = d + 2.8
        }
        return Clip(duration: duration, keys: keys)
    }
}

/// Re-anchors a point written for the standard layout onto another layout, so clips follow the
/// layout's face and paws.
public struct ClipAnchors: Sendable {
    let l: CatLayout
    let s = CatLayout.standard
    public init(_ l: CatLayout) { self.l = l }
    public func pawL(_ x: CGFloat, _ y: CGFloat) -> CGPoint { l.restPawL + (CGPoint(x: x, y: y) - s.restPawL) }
    public func pawR(_ x: CGFloat, _ y: CGFloat) -> CGPoint { l.restPawR + (CGPoint(x: x, y: y) - s.restPawR) }
    public func mouth(_ x: CGFloat, _ y: CGFloat) -> CGPoint { l.mouth + (CGPoint(x: x, y: y) - s.mouth) }
    public func eyeR(_ x: CGFloat, _ y: CGFloat) -> CGPoint { l.eyeR + (CGPoint(x: x, y: y) - s.eyeR) }
}

/// A registered clip: its name (which becomes the clip's id), whether it may play mirrored, and how to build it for a layout.
/// Paw targets are written as points on the standard layout and re-anchored with `ClipAnchors`.
public struct ClipSpec: Sendable {
    public let id: ClipID
    /// Played left-right mirrored half the time (decided when it starts).
    public let mirrorsRandomly: Bool
    public let build: @Sendable (ClipAnchors) -> Clip

    public init(_ name: String, mirrorsRandomly: Bool = false, build: @escaping @Sendable (ClipAnchors) -> Clip) {
        self.id = ClipID(name)
        self.mirrorsRandomly = mirrorsRandomly
        self.build = build
    }

    public func clip(for layout: CatLayout = .standard) -> Clip {
        var clip = build(ClipAnchors(layout))
        clip.id = id
        return clip
    }
}
