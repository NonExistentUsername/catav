import CoreGraphics
import Foundation

/// A channel a clip can push. Values are *additive* deltas on top of the mood pose,
/// except `pawLWeight`/`pawRWeight`, which blend the paw toward the key's paw point.
public enum PoseChannel: Hashable, Sendable {
    case bodyLean, bodyLift, bodySquash, headX, headY, headTilt, earL, earR
    case eyeOpen, pupil, gazeX, gazeY, mouthOpen, tongue, whiskers, shoulderLift
    case tailBase, tailCurl, pawLWeight, pawRWeight, lidTilt, eyeSmile, pawScale, yawn
}

public struct ClipKey: Sendable {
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

public enum ClipID: Sendable, Equatable {
    case idle(IdleAction)
    case startle, gentleWake, enterTap, earsFlat, landing, settleToSleep, knead, bigStretch

    public static var all: [ClipID] {
        IdleAction.allCases.map(ClipID.idle) + [.startle, .gentleWake, .enterTap, .earsFlat, .landing,
                                                .settleToSleep, .knead, .bigStretch]
    }
}

public struct ClipSample: Sendable {
    public var values: [PoseChannel: CGFloat] = [:]
    public var pawL: CGPoint?
    public var pawR: CGPoint?
}

/// Keyframed motion with smooth (ease-in-out) interpolation between keys.
public struct Clip: Sendable {
    public let id: ClipID
    public let duration: Double
    public let keys: [ClipKey]
    public let loops: Bool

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

    // MARK: - Library

    /// Paw targets are written as today's points on the standard layout and re-anchored to `layout`
    /// (rest paws, mouth, eyes), so clips follow wherever the illustrator put the face and paws.
    public static func make(_ id: ClipID, layout l: CatLayout = .standard) -> Clip {
        let a = Anchors(l)
        switch id {
        case .idle(let action): return idleClip(action, a)
        case .startle:
            return Clip(id: id, duration: 0.55, keys: [
                ClipKey(0),
                ClipKey(0.08, [.bodyLift: -4, .eyeOpen: 0.28, .pupil: 0.55, .earL: -0.4, .earR: -0.4, .whiskers: -0.2]),
                ClipKey(0.25, [.bodyLift: -1.5, .eyeOpen: 0.2, .pupil: 0.45, .earL: -0.3, .earR: -0.3]),
                ClipKey(0.55),
            ], loops: false)
        case .gentleWake:
            return Clip(id: id, duration: 1.7, keys: [
                ClipKey(0, [.eyeOpen: -0.6, .earL: 0.2, .earR: 0.2]),
                ClipKey(0.5, [.eyeOpen: -0.5, .mouthOpen: 0.55, .headY: -1.5, .earL: 0.25, .earR: 0.25]),
                ClipKey(0.9, [.eyeOpen: -0.2, .mouthOpen: 0.1, .bodyLift: -2.5, .shoulderLift: -2]),
                ClipKey(1.7),
            ], loops: false)
        case .enterTap:
            return Clip(id: id, duration: 0.32, keys: [
                ClipKey(0),
                ClipKey(0.07, [.bodyLift: 1.8, .headY: 1.2, .earL: -0.1, .earR: -0.1]),
                ClipKey(0.32),
            ], loops: false)
        case .earsFlat:
            return Clip(id: id, duration: 1.25, keys: [
                ClipKey(0),
                ClipKey(0.12, [.earL: 0.75, .earR: 0.75, .whiskers: 0.45, .pupil: -0.2, .headY: 1.5]),
                ClipKey(0.9, [.earL: 0.7, .earR: 0.7, .whiskers: 0.4, .pupil: -0.18, .headY: 1.5]),
                ClipKey(1.25),
            ], loops: false)
        case .landing:
            return Clip(id: id, duration: 0.42, keys: [
                ClipKey(0),
                ClipKey(0.06, [.bodySquash: 0.28, .bodyLift: 2.2, .earL: 0.15, .earR: 0.15]),
                ClipKey(0.42),
            ], loops: false)
        case .settleToSleep:
            return Clip(id: id, duration: 1.5, keys: [
                ClipKey(0),
                ClipKey(0.4, [.bodyLean: -3, .headTilt: -0.08]),
                ClipKey(0.85, [.bodyLean: 2.5, .headTilt: 0.06, .bodyLift: -1]),
                ClipKey(1.5),
            ], loops: false)
        case .knead:
            return Clip(id: id, duration: 0.9, keys: [
                ClipKey(0, [.pawLWeight: 1, .pawRWeight: 1], pawL: a.pawL(89, 113.5), pawR: a.pawR(111, 108.5)),
                ClipKey(0.45, [.pawLWeight: 1, .pawRWeight: 1], pawL: a.pawL(89, 108.5), pawR: a.pawR(111, 113.5)),
                ClipKey(0.9, [.pawLWeight: 1, .pawRWeight: 1], pawL: a.pawL(89, 113.5), pawR: a.pawR(111, 108.5)),
            ], loops: true)
        case .bigStretch:
            return stretchClip(id: id, duration: 2.6, thenSlowBlink: true, a)
        }
    }

    /// Re-anchors a point written for the standard layout onto another layout.
    struct Anchors {
        let l: CatLayout
        let s = CatLayout.standard
        init(_ l: CatLayout) { self.l = l }
        func pawL(_ x: CGFloat, _ y: CGFloat) -> CGPoint { l.restPawL + (CGPoint(x: x, y: y) - s.restPawL) }
        func pawR(_ x: CGFloat, _ y: CGFloat) -> CGPoint { l.restPawR + (CGPoint(x: x, y: y) - s.restPawR) }
        func mouth(_ x: CGFloat, _ y: CGFloat) -> CGPoint { l.mouth + (CGPoint(x: x, y: y) - s.mouth) }
        func eyeR(_ x: CGFloat, _ y: CGFloat) -> CGPoint { l.eyeR + (CGPoint(x: x, y: y) - s.eyeR) }
    }

    private static func stretchClip(id: ClipID, duration d: Double, thenSlowBlink: Bool = false, _ a: Anchors) -> Clip {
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
        return Clip(id: id, duration: duration, keys: keys, loops: false)
    }

    private static func idleClip(_ action: IdleAction, _ a: Anchors) -> Clip {
        let id = ClipID.idle(action)
        switch action {
        case .lookAround:
            return Clip(id: id, duration: 2.6, keys: [
                ClipKey(0),
                ClipKey(0.35, [.gazeX: -1, .headTilt: -0.09, .headX: -2]),
                ClipKey(1.0, [.gazeX: -1, .headTilt: -0.09, .headX: -2]),
                ClipKey(1.45, [.gazeX: 1, .gazeY: -0.35, .headTilt: 0.08, .headX: 2]),
                ClipKey(2.05, [.gazeX: 1, .gazeY: -0.35, .headTilt: 0.08, .headX: 2]),
                ClipKey(2.6),
            ], loops: false)
        case .earTwitch:
            return Clip(id: id, duration: 0.5, keys: [
                ClipKey(0),
                ClipKey(0.07, [.earL: 0.45]),
                ClipKey(0.18, [.earL: -0.12]),
                ClipKey(0.32, [.earL: 0.1]),
                ClipKey(0.5),
            ], loops: false)
        case .groom:
            let mouthPaw = a.mouth(104, 85), lick = a.mouth(104, 83.5)
            let lap: [PoseChannel: CGFloat] = [.pawRWeight: 1, .headTilt: 0.14, .headY: 4, .eyeOpen: -0.9, .tongue: 1]
            let rest: [PoseChannel: CGFloat] = [.pawRWeight: 1, .headTilt: 0.1, .headY: 2.5, .eyeOpen: -0.9]
            let wash: [PoseChannel: CGFloat] = [.pawRWeight: 1, .headTilt: 0.26, .headY: 5, .earR: 0.45, .eyeOpen: -0.9]
            return Clip(id: id, duration: 4.6, keys: [
                ClipKey(0),
                ClipKey(0.2, [.headY: -1]),
                ClipKey(0.65, [.pawRWeight: 1, .headTilt: 0.12, .headY: 3, .eyeOpen: -0.85], pawR: mouthPaw),
                ClipKey(0.95, lap, pawR: lick), ClipKey(1.2, rest, pawR: mouthPaw),
                ClipKey(1.5, lap, pawR: lick), ClipKey(1.75, rest, pawR: mouthPaw),
                ClipKey(2.05, lap, pawR: lick), ClipKey(2.35, rest, pawR: mouthPaw),
                ClipKey(2.75, wash, pawR: a.mouth(113, 79)),
                ClipKey(3.05, wash, pawR: a.mouth(119, 70)),
                ClipKey(3.35, wash, pawR: a.mouth(121, 63)),
                ClipKey(3.75, [.pawRWeight: 1, .headTilt: 0.1, .headY: 2, .eyeOpen: -0.5], pawR: a.mouth(112, 86)),
                ClipKey(4.6),
            ], loops: false)
        case .stretch:
            return stretchClip(id: id, duration: 2.8, a)
        case .yawn:
            let wide: [PoseChannel: CGFloat] = [.yawn: 1, .mouthOpen: 1, .eyeOpen: -0.95, .eyeSmile: 0.4, .headY: -4, .earL: 0.45, .earR: 0.45, .whiskers: 0.45]
            return Clip(id: id, duration: 2.5, keys: [
                ClipKey(0),
                ClipKey(0.7, [.mouthOpen: 0.6, .eyeOpen: -0.8, .eyeSmile: 0.25, .headY: -2.5, .earL: 0.3, .earR: 0.3, .whiskers: 0.3]),
                ClipKey(1.0, wide),
                ClipKey(1.6, wide),
                ClipKey(1.85, [.mouthOpen: 0, .eyeOpen: -0.5, .headY: -1]),
                ClipKey(1.95, [.tongue: 1, .eyeOpen: -0.4]),
                ClipKey(2.25, [.tongue: 0, .eyeOpen: -0.2]),
                ClipKey(2.35, [.headX: 0.8]),
                ClipKey(2.42, [.headX: -0.8]),
                ClipKey(2.5),
            ], loops: false)
        case .tailCurl:
            return Clip(id: id, duration: 2.4, keys: [
                ClipKey(0),
                ClipKey(0.7, [.tailBase: -0.45, .tailCurl: -0.9]),
                ClipKey(1.4, [.tailBase: -0.45, .tailCurl: -0.9]),
                ClipKey(1.9, [.tailBase: 0.08, .tailCurl: 0.25]),
                ClipKey(2.4),
            ], loops: false)
        case .sitShift:
            return Clip(id: id, duration: 1.6, keys: [
                ClipKey(0),
                ClipKey(0.4, [.bodyLean: -3, .bodyLift: 1]),
                ClipKey(0.9, [.bodyLean: 2, .bodyLift: -0.5]),
                ClipKey(1.6),
            ], loops: false)
        case .slowBlink:
            return Clip(id: id, duration: 1.8, keys: [
                ClipKey(0),
                ClipKey(0.6, [.eyeOpen: -0.94, .eyeSmile: 0.45, .headTilt: 0.05, .earL: 0.08, .earR: 0.08]),
                ClipKey(1.0, [.eyeOpen: -0.94, .eyeSmile: 0.45, .headTilt: 0.05, .earL: 0.08, .earR: 0.08]),
                ClipKey(1.8),
            ], loops: false)
        case .wave:
            let hi = a.eyeR(139, 66), lo = a.eyeR(134, 73)
            return Clip(id: id, duration: 2.2, keys: [
                ClipKey(0),
                ClipKey(0.35, [.pawRWeight: 1, .eyeOpen: 0.1, .headTilt: 0.08, .earR: -0.1], pawR: hi),
                ClipKey(0.6, [.pawRWeight: 1, .eyeOpen: 0.1, .headTilt: 0.06], pawR: lo),
                ClipKey(0.85, [.pawRWeight: 1, .eyeOpen: 0.1, .headTilt: 0.08], pawR: hi),
                ClipKey(1.1, [.pawRWeight: 1, .eyeOpen: 0.1, .headTilt: 0.06], pawR: lo),
                ClipKey(1.35, [.pawRWeight: 1, .eyeOpen: 0.1, .headTilt: 0.08], pawR: hi),
                ClipKey(1.8, [.pawRWeight: 1, .headTilt: 0.04], pawR: a.eyeR(128, 78)),
                ClipKey(2.2),
            ], loops: false)
        }
    }
}
