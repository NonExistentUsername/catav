import CoreGraphics
import Foundation

public extension Gesture {
    /// The left paw lifts a small glowing chip off the keys up to the chest.
    static let pickUpChip = Gesture(name: "pickUpChip", clip: ClipSpec("pickUpChip") { a in
        Clip(duration: 0.7, keys: [
            ClipKey(0),
            ClipKey(0.15, [.pawLWeight: 1, .headY: 1, .gazeY: 0.5], pawL: a.pawL(92, 104)),
            ClipKey(0.4, [.pawLWeight: 1, .headY: 0.5, .gazeY: 0.3, .eyeSmile: 0.2], pawL: a.pawL(94, 98)),
            ClipKey(0.7),
        ])
    })

    /// The chip patted down onto the keyboard's middle.
    static let patChip = Gesture(name: "patChip", clip: ClipSpec("patChip") { a in
        Clip(duration: 0.6, keys: [
            ClipKey(0),
            ClipKey(0.15, [.pawLWeight: 1, .gazeY: 0.6], pawL: a.pawL(96, 101)),
            ClipKey(0.3, [.pawLWeight: 1, .bodyLift: 0.6, .gazeY: 0.7], pawL: a.pawL(97, 110.5)),
            ClipKey(0.45, [.pawLWeight: 1, .gazeY: 0.5, .eyeSmile: 0.25], pawL: a.pawL(97, 110.5)),
            ClipKey(0.6),
        ])
    })

    /// ⌘V with nothing held: a small pat.
    static let smallPat = Gesture(name: "smallPat", clip: ClipSpec("smallPat") { a in
        Clip(duration: 0.4, keys: [
            ClipKey(0),
            ClipKey(0.12, [.pawLWeight: 1], pawL: a.pawL(93, 106)),
            ClipKey(0.24, [.pawLWeight: 1, .bodyLift: 0.3], pawL: a.pawL(94, 110.5)),
            ClipKey(0.4),
        ])
    })

    /// ⌘S: a firm right-paw stamp on the front edge, then a satisfied slow blink.
    static let saveStamp = Gesture(name: "saveStamp", clip: ClipSpec("saveStamp") { a in
        Clip(duration: 0.8, keys: [
            ClipKey(0),
            ClipKey(0.2, [.pawRWeight: 1, .headY: -0.5, .shoulderLift: 1], pawR: a.pawR(108, 99)),
            ClipKey(0.36, [.pawRWeight: 1, .bodyLift: 1.2, .headY: 1], pawR: a.pawR(106, 113)),
            ClipKey(0.5, [.pawRWeight: 1, .bodyLift: 0.4, .eyeOpen: -0.85, .eyeSmile: 0.35], pawR: a.pawR(106, 112)),
            ClipKey(0.68, [.eyeOpen: -0.5, .eyeSmile: 0.3]),
            ClipKey(0.8),
        ])
    })

    /// A key held down: the cat leans into it, tilts its head and looks at the person.
    static let leanOnKey = Gesture(name: "leanOnKey", clip: ClipSpec("leanOnKey") { _ in
        Clip(duration: 1.4, keys: [
            ClipKey(0),
            ClipKey(0.25, [.shoulderLift: -1.5, .bodyLean: 1.2, .headTilt: 0.08, .gazeY: -0.45]),
            ClipKey(0.5, [.shoulderLift: -1.8, .bodyLean: 1.5, .headTilt: 0.1, .gazeY: -0.5]),
            ClipKey(0.75, [.shoulderLift: -1.4, .bodyLean: 1.1, .headTilt: 0.07, .gazeY: -0.5]),
            ClipKey(1.0, [.shoulderLift: -1.7, .bodyLean: 1.4, .headTilt: 0.1, .gazeY: -0.5, .earL: -0.15]),
            ClipKey(1.4),
        ])
    })

    /// Caps Lock shouting: ears back, eyes wide, a little lean back.
    static let capsShout = Gesture(name: "capsShout", clip: ClipSpec("capsShout") { _ in
        Clip(duration: 0.9, keys: [
            ClipKey(0),
            ClipKey(0.1, [.earL: 0.7, .earR: 0.7, .eyeOpen: 0.35, .pupil: -0.25, .bodyLift: -1.5, .whiskers: 0.4]),
            ClipKey(0.6, [.earL: 0.65, .earR: 0.65, .eyeOpen: 0.3, .pupil: -0.2, .bodyLift: -1.2, .whiskers: 0.35]),
            ClipKey(0.9),
        ])
    })
}
