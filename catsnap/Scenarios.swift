import AppKit
import CatKit

/// Something that happens to the cat during a scene.
enum Ev: Sendable {
    case key(KeyEvent), play(IdleAction), pointer(CGPoint), secure(Bool), activity

    @MainActor func apply(_ v: CatView) {
        switch self {
        case .key(let e): v.handle(e)
        case .play(let a): v.play(a)
        case .pointer(let p): v.pointer(canvas: p)
        case .secure(let on): v.secureInput(on)
        case .activity: v.activity(anyInput: 0, keyboard: 0)
        }
    }
}

typealias TimedEv = (t: Double, ev: Ev)

/// A scripted scene: events at times, frames captured at times.
struct Scenario {
    var name: String
    var events: [TimedEv] = []
    var captures: [Double]
    var fps: Double = 60
    var config = BrainConfig()
    var theme: CatTheme?
}

@MainActor
enum Scenarios {
    static func key(_ code: KeyCode, _ chars: String, at t: Double, hold: Double = 0.07) -> [TimedEv] {
        [
            (t, .key(KeyEvent(kind: .down, code: code, characters: chars, time: 0))),
            (t + hold, .key(KeyEvent(kind: .up, code: code, characters: chars, time: 0))),
        ]
    }

    static func type(_ text: String, from start: Double, every dt: Double) -> [TimedEv] {
        var out: [TimedEv] = []
        var t = start
        for ch in text {
            if let code = DemoKeys.code(for: ch) { out += key(code, String(ch), at: t) }
            t += dt
        }
        return out
    }

    static func stride(_ from: Double, _ to: Double, _ by: Double) -> [Double] {
        Array(Swift.stride(from: from, through: to + 1e-9, by: by))
    }

    static func named(_ name: String) -> Scenario? {
        if name.hasPrefix("action:"), let a = IdleAction(rawValue: String(name.dropFirst(7))) {
            let d = a.duration + 0.4
            return Scenario(name: name, events: [(0.3, .play(a))],
                            captures: (0..<12).map { 0.3 + d * Double($0) / 11 })
        }
        switch name {
        case "idle":
            return Scenario(name: name, captures: stride(0.5, 6, 0.5))
        case "typing":
            return Scenario(name: name, events: type("hello world", from: 0.5, every: 0.15),
                            captures: stride(0.5, 2.0, 0.1))
        case "shortcut":
            return Scenario(name: name, events: [
                (0.5, .key(KeyEvent(kind: .flagsChanged(isDown: true), code: .command, time: 0))),
                (1.1, .key(KeyEvent(kind: .flagsChanged(isDown: false), code: .command, time: 0))),
            ] + [
                (0.75, .key(KeyEvent(kind: .down, code: .c, characters: "c", modifiers: [.command], time: 0))),
                (0.87, .key(KeyEvent(kind: .up, code: .c, characters: "c", modifiers: [.command], time: 0))),
            ], captures: stride(0.4, 1.5, 0.1))
        case "enter":
            return Scenario(name: name, events: type("ok", from: 0.5, every: 0.18) + key(.return, "\r", at: 1.0),
                            captures: stride(0.9, 1.65, 0.05))
        case "deleteSpree":
            return Scenario(name: name, events: (0..<6).flatMap { key(.delete, "\u{7f}", at: 0.5 + Double($0) * 0.22) },
                            captures: stride(0.4, 2.6, 0.2))
        case "fallAsleep":
            return Scenario(name: name, captures: [5, 40, 61, 75, 100, 119, 120.6, 121.2, 122, 124, 128, 131], fps: 30)
        case "wake":
            return Scenario(name: name, events: key(.j, "j", at: 125.5),
                            captures: [124, 125.52, 125.58, 125.64, 125.7, 125.8, 125.95, 126.2, 126.5, 127, 127.5, 128], fps: 30)
        case "petting":
            var ev: [TimedEv] = []
            var t = 1.0, i = 0
            while t < 6 {
                let x: CGFloat = i % 2 == 0 ? 86 : 114
                ev.append((t, .pointer(CGPoint(x: x, y: 52))))
                t += 0.14; i += 1
            }
            return Scenario(name: name, events: ev, captures: stride(0.5, 6, 0.5))
        case "secure":
            var ev: [TimedEv] = [(0.9, .secure(true))]
            for t in stride(1.0, 3.0, 0.1) { ev.append((t, .activity)) }
            return Scenario(name: name, events: ev, captures: stride(0.5, 6.5, 0.5))
        case "breakNudge":
            var c = BrainConfig()
            c.breakReminder = 3
            let ev = Swift.stride(from: 0.5, through: 6.0, by: 0.5).flatMap { key(.a, "a", at: $0) }
            return Scenario(name: name, events: ev, captures: stride(2.5, 8, 0.5), config: c)
        default:
            return nil
        }
    }

    /// The eight key poses of the illustrator's pose sheet, reproduced by the real rig.
    static func keyPoses() -> [(label: String, events: [TimedEv], at: Double, config: BrainConfig)] {
        var petting: [TimedEv] = []
        var t = 1.0, i = 0
        while t < 3.2 {
            petting.append((t, .pointer(CGPoint(x: i % 2 == 0 ? 86 : 114, y: 52))))
            t += 0.14; i += 1
        }
        var secure: [TimedEv] = [(0.9, .secure(true))]
        for s in stride(1.0, 1.5, 0.1) { secure.append((s, .activity)) }
        return [
            ("Resting", [], 0.5, BrainConfig()),
            ("Pressing G", key(.g, "g", at: 0.05), 0.14, BrainConfig()),
            ("Reaching Q", key(.q, "q", at: 0.05), 0.14, BrainConfig()),
            ("Paw lifted", key(.d, "d", at: 0.05), 0.27, BrainConfig()),
            ("Asleep", [], 125, BrainConfig()),
            ("Covering eyes", secure, 1.5, BrainConfig()),
            ("Petted", petting, 3, BrainConfig()),
            ("Mid-yawn", [(0.3, .play(.yawn))], 1.6, BrainConfig()),
        ]
    }

    /// One still per look: every fur, accessory, eye color and keyboard finish.
    static func galleryThemes() -> [(String, CatTheme)] {
        var out: [(String, CatTheme)] = []
        for fur in FurColor.allCases { out.append((fur.displayName, CatTheme(fur: fur))) }
        for acc in Accessory.allCases where acc != .none { out.append((acc.displayName, CatTheme(accessory: acc))) }
        for eyes in EyeColor.allCases where eyes != .gold { out.append(("\(eyes.displayName) eyes", CatTheme(eyes: eyes))) }
        for kb in KeyboardFinish.allCases where kb != .spaceGray {
            out.append((kb.displayName, CatTheme(fur: .ginger, keyboard: kb)))
        }
        return out
    }
}
