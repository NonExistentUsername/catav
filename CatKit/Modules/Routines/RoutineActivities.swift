import CoreGraphics
import Foundation

// The routines' clips. Weight 0: only the routine mood plays them.

public extension Activity {
    /// A meal: looks down at the bowl, sets its paws wide, lowers its head into the bowl and munches,
    /// pausing to chew and glance up twice, then licks its lips. About 30 s.
    static let eatMeal = Activity(name: "eatMeal", weight: 0, sleepyWeight: 0, clip: ClipSpec("eatMeal") { a in
        let wide = (l: a.pawL(80, 110.5), r: a.pawR(120, 110.5))
        let paws: [PoseChannel: CGFloat] = [.pawLWeight: 1, .pawRWeight: 1]
        func with(_ v: [PoseChannel: CGFloat]) -> [PoseChannel: CGFloat] { v.merging(paws) { a, _ in a } }
        let look = with([.gazeY: 0.85, .headY: 3, .earL: -0.15, .earR: -0.15])
        let down = with([.headY: 27, .eyeOpen: -0.9, .earL: 0.05, .earR: 0.05, .headTilt: 0.03])
        let bite = with([.headY: 28.2, .eyeOpen: -0.9, .mouthOpen: 0.3, .earL: 0.08, .earR: 0.08, .headTilt: -0.02])
        let chew = with([.headY: 12, .eyeOpen: -0.35, .mouthOpen: 0.12, .gazeY: 0.2])
        let chewShut = with([.headY: 12.4, .eyeOpen: -0.4])
        let glance = with([.headY: 11, .eyeOpen: 0, .gazeY: -0.1])
        var keys = [ClipKey(0), ClipKey(0.6, [.gazeY: 0.85, .headY: 3, .earL: -0.15, .earR: -0.15]),
                    ClipKey(1.5, look, pawL: wide.l, pawR: wide.r)]
        func munch(from t0: Double, to t1: Double) {
            keys.append(ClipKey(t0, down, pawL: wide.l, pawR: wide.r))
            var t = t0 + 0.2, k = 0
            while t < t1 {
                keys.append(ClipKey(t, k % 2 == 0 ? bite : down, pawL: wide.l, pawR: wide.r))
                t += 0.19; k += 1
            }
        }
        func pause(from t0: Double) {
            keys.append(ClipKey(t0, chew, pawL: wide.l, pawR: wide.r))
            keys.append(ClipKey(t0 + 0.45, chewShut, pawL: wide.l, pawR: wide.r))
            keys.append(ClipKey(t0 + 0.9, chew, pawL: wide.l, pawR: wide.r))
            keys.append(ClipKey(t0 + 1.4, glance, pawL: wide.l, pawR: wide.r))
            keys.append(ClipKey(t0 + 2.2, glance, pawL: wide.l, pawR: wide.r))
        }
        munch(from: 2.4, to: 9.4)
        pause(from: 9.8)
        munch(from: 12.4, to: 19.2)
        pause(from: 19.6)
        munch(from: 22.2, to: 26.8)
        let lick = with([.headY: 4, .tongue: 1, .eyeSmile: 0.3, .eyeOpen: -0.3])
        let lips = with([.headY: 4, .eyeSmile: 0.3, .eyeOpen: -0.3])
        keys += [ClipKey(27.2, lips, pawL: wide.l, pawR: wide.r), ClipKey(27.6, lick, pawL: wide.l, pawR: wide.r),
                 ClipKey(27.95, lips, pawL: wide.l, pawR: wide.r), ClipKey(28.3, lick, pawL: wide.l, pawR: wide.r),
                 ClipKey(28.7, lips, pawL: wide.l, pawR: wide.r), ClipKey(29.3, [.eyeSmile: 0.2]), ClipKey(30)]
        return Clip(duration: 30, keys: keys)
    })

    /// A thorough wash: licks the right paw and wipes over the face and ear (twice), the same on the
    /// left, licks its chest, then a contented slow blink. About 24 s.
    static let wash = Activity(name: "wash", weight: 0, sleepyWeight: 0, clip: ClipSpec("wash") { a in
        var keys = [ClipKey(0)]
        func side(_ right: Bool, from t0: Double) {
            let s: CGFloat = right ? 1 : -1
            let paw: PoseChannel = right ? .pawRWeight : .pawLWeight
            let ear: PoseChannel = right ? .earR : .earL
            func at(_ x: CGFloat, _ y: CGFloat) -> CGPoint { a.mouth(100 + (x - 100) * s, y) }
            let lap: [PoseChannel: CGFloat] = [paw: 1, .headTilt: 0.14 * s, .headY: 4, .eyeOpen: -0.9, .tongue: 1]
            let rest: [PoseChannel: CGFloat] = [paw: 1, .headTilt: 0.1 * s, .headY: 2.5, .eyeOpen: -0.9]
            let wipe: [PoseChannel: CGFloat] = [paw: 1, .headTilt: 0.26 * s, .headY: 5, ear: 0.45, .eyeOpen: -0.9]
            func key(_ t: Double, _ v: [PoseChannel: CGFloat], _ p: CGPoint) {
                keys.append(right ? ClipKey(t0 + t, v, pawR: p) : ClipKey(t0 + t, v, pawL: p))
            }
            key(0.45, [paw: 1, .headTilt: 0.12 * s, .headY: 3, .eyeOpen: -0.85], at(104, 85))
            for k in 0..<3 {
                key(0.75 + Double(k) * 0.55, lap, at(104, 83.5))
                key(1.0 + Double(k) * 0.55, rest, at(104, 85))
            }
            for round in 0..<2 {
                let r = 2.5 + Double(round) * 1.0
                key(r, wipe, at(113, 79))
                key(r + 0.3, wipe, at(119, 70))
                key(r + 0.6, wipe, at(121, 63))
            }
            key(4.7, [paw: 1, .headTilt: 0.08 * s, .headY: 2, .eyeOpen: -0.6], at(110, 86))
        }
        side(true, from: 0)
        side(true, from: 4.8)
        keys.append(ClipKey(9.8))
        side(false, from: 10)
        side(false, from: 14.8)
        let chest: [PoseChannel: CGFloat] = [.headY: 9, .headTilt: 0.12, .eyeOpen: -0.95, .headX: 1.5]
        let chestLick: [PoseChannel: CGFloat] = [.headY: 10, .headTilt: 0.1, .eyeOpen: -0.95, .headX: 1.2, .tongue: 1]
        keys += [ClipKey(19.8), ClipKey(20.3, chest), ClipKey(20.6, chestLick), ClipKey(20.9, chest), ClipKey(21.2, chestLick),
                 ClipKey(21.5, chest), ClipKey(21.8, chestLick), ClipKey(22.2, [.eyeOpen: -0.2]),
                 ClipKey(22.6, [.eyeOpen: -0.95, .eyeSmile: 0.6]), ClipKey(23.4, [.eyeOpen: -0.6, .eyeSmile: 0.6]),
                 ClipKey(24)]
        return Clip(duration: 24, keys: keys)
    })

    /// A trip to the litter box: glances left and right, hops down behind the keyboard (the ear tips
    /// peek once), scratches out of sight (the litter puffs), then pops back up looking proud. About 16 s.
    /// A paper clip on the keyboard's edge: the cat notices it, bats it twice while looking at the
    /// person, then nudges it off the edge and watches it go. About 14 s.
    static let batPaperClip = Activity(name: "batPaperClip", weight: 0, sleepyWeight: 0, clip: ClipSpec("batPaperClip") { a in
        let notice: [PoseChannel: CGFloat] = [.gazeX: 0.7, .gazeY: 0.75, .headTilt: 0.06, .headY: 2, .earL: -0.25, .earR: -0.25]
        let look: [PoseChannel: CGFloat] = [.gazeX: 0, .gazeY: -0.45, .headTilt: 0.04, .earL: -0.2, .earR: -0.2]
        func bat(_ t0: Double, _ p: CGPoint) -> [ClipKey] {
            [ClipKey(t0, [.pawRWeight: 1, .gazeY: 0.6], pawR: a.pawR(118, 104)),
             ClipKey(t0 + 0.18, [.pawRWeight: 1, .gazeY: 0.7, .bodyLift: 0.4], pawR: p),
             ClipKey(t0 + 0.45, [.pawRWeight: 1, .gazeY: -0.3], pawR: a.pawR(117, 106))]
        }
        var keys = [ClipKey(0), ClipKey(0.8, notice), ClipKey(2.4, notice)]
        keys += bat(2.8, a.pawR(121, 108.5))
        keys += [ClipKey(3.6, look), ClipKey(5.4, look)]
        keys += bat(5.8, a.pawR(121, 108.5))
        keys += [ClipKey(6.6, look), ClipKey(9.2, look)]
        keys += [ClipKey(9.6, [.pawRWeight: 1, .gazeY: 0.7, .gazeX: 0.6], pawR: a.pawR(118, 106)),
                 ClipKey(10.1, [.pawRWeight: 1, .gazeY: 0.75, .gazeX: 0.7, .bodyLean: 0.8], pawR: a.pawR(127, 108.5)),
                 ClipKey(10.6, [.gazeY: 0.9, .gazeX: 0.7, .headTilt: 0.1]),
                 ClipKey(11.4, [.gazeY: 0.9, .gazeX: 0.7, .headTilt: 0.1]),
                 ClipKey(12.2, [.gazeY: -0.45, .eyeSmile: 0.45, .eyeOpen: -0.25]),
                 ClipKey(13.4, [.gazeY: -0.4, .eyeSmile: 0.4, .eyeOpen: -0.2]),
                 ClipKey(14)]
        return Clip(duration: 14, keys: keys)
    })

    static let litterTrip = Activity(name: "litterTrip", weight: 0, sleepyWeight: 0, clip: ClipSpec("litterTrip") { _ in
        let alert: [PoseChannel: CGFloat] = [.earL: -0.2, .earR: -0.2, .eyeOpen: 0.1]
        let proud: [PoseChannel: CGFloat] = [.eyeSmile: 0.55, .eyeOpen: -0.2, .headY: -1.2, .headTilt: 0.06, .earL: -0.25, .earR: -0.25]
        return Clip(duration: 16, keys: [
            ClipKey(0),
            ClipKey(0.4, alert.merging([.gazeX: -0.8, .headX: -2]) { a, _ in a }),
            ClipKey(0.9, alert.merging([.gazeX: 0.8, .headX: 2]) { a, _ in a }),
            ClipKey(1.25, alert),
            ClipKey(1.45, [.bodyLift: -2.5, .headY: -2, .earL: -0.2, .earR: -0.2]),   // a little spring up …
            ClipKey(2.0, [.duck: 1, .earL: 0.1, .earR: 0.1]),                        // … and down out of sight
            ClipKey(3.3, [.duck: 1]),
            ClipKey(3.7, [.duck: 0.8, .earL: -0.25, .earR: -0.25]),                  // ear tips peek
            ClipKey(4.3, [.duck: 0.8, .earL: -0.25, .earR: -0.25]),
            ClipKey(4.7, [.duck: 1]),
            ClipKey(10.9, [.duck: 1]),
            ClipKey(11.45, proud.merging([.duck: 0]) { a, _ in a }),                  // pops back up
            ClipKey(11.7, proud.merging([.bodyLift: -1.5]) { a, _ in a }),
            ClipKey(12.0, proud),
            ClipKey(15.0, proud),
            ClipKey(16),
        ], markers: [ClipMarker(name: "scratch", at: 5)])
    })
}
