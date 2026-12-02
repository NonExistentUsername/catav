import CoreGraphics
import Foundation
@testable import CatKit

/// Something that happens to the cat during a golden scenario.
enum GoldenEvent: Sendable {
    case key(KeyEvent)
    case pointer(CGPoint?, overCat: Bool)
    case activity(any: Double, keyboard: Double)
    case secure(Bool)
    case bedtime(Bool)
    case nap
    case dragBegan
    case dragEnded
    case force(Activity)
    case reconcile(ModifierSet)
    case resetTransient
    case grab(Bool)
    case reduceMotion(Bool)
    case stimulus(any Stimulus)
    /// The person changes a setting (a module switch or option).
    case config(BrainConfig)
}

/// A scripted scene played through `CatBrain` + `CatAnimator` with fixed seeds.
struct GoldenScenario: Sendable {
    var name: String
    var config = BrainConfig()
    var duration: Double
    var fps: Double = 30
    var events: [(t: Double, e: GoldenEvent)] = []
}

enum GoldenScenarios {
    // MARK: Event helpers

    static func tap(_ code: KeyCode, _ chars: String, at t: Double, hold: Double = 0.07) -> [(t: Double, e: GoldenEvent)] {
        [(t, .key(KeyEvent(kind: .down, code: code, characters: chars, time: t))),
         (t + hold, .key(KeyEvent(kind: .up, code: code, characters: chars, time: t + hold)))]
    }

    static func type(_ text: String, from start: Double, every dt: Double) -> [(t: Double, e: GoldenEvent)] {
        var out: [(t: Double, e: GoldenEvent)] = []
        for (i, ch) in text.enumerated() {
            if let code = DemoKeys.code(for: ch) { out += tap(code, String(ch), at: start + Double(i) * dt) }
        }
        return out
    }

    static func flags(_ code: KeyCode, down: Bool, _ mods: ModifierSet, at t: Double) -> (t: Double, e: GoldenEvent) {
        (t, .key(KeyEvent(kind: .flagsChanged(isDown: down), code: code, modifiers: mods, time: t)))
    }

    static func strokes(from: Double, to: Double) -> [(t: Double, e: GoldenEvent)] {
        var out: [(t: Double, e: GoldenEvent)] = []
        var t = from, i = 0
        while t <= to + 1e-9 {
            out.append((t, .pointer(CGPoint(x: i % 2 == 0 ? 86 : 114, y: 52), overCat: true)))
            t += 0.14; i += 1
        }
        return out
    }

    static func every(_ step: Double, from: Double, to: Double, _ e: GoldenEvent) -> [(t: Double, e: GoldenEvent)] {
        var out: [(t: Double, e: GoldenEvent)] = []
        var k = 0
        while from + Double(k) * step <= to + 1e-9 { out.append((from + Double(k) * step, e)); k += 1 }
        return out
    }

    static func config(_ change: (inout BrainConfig) -> Void) -> BrainConfig {
        var c = BrainConfig()
        change(&c)
        return c
    }

    // MARK: Scenarios

    static let all: [GoldenScenario] = [
        GoldenScenario(name: "typing", duration: 4, events: type("hello world", from: 0.5, every: 0.12)),
        GoldenScenario(name: "zone", duration: 10, events: {
            var out: [(t: Double, e: GoldenEvent)] = []
            let letters = Array("abcdefghijklmnopqrstuvwxyz")
            var k = 0
            while 0.2 + Double(k) * 0.1 <= 8 + 1e-9 {
                let ch = letters[k % letters.count]
                out += tap(DemoKeys.code(for: ch)!, String(ch), at: 0.2 + Double(k) * 0.1, hold: 0.05)
                k += 1
            }
            return out
        }()),
        GoldenScenario(name: "deleteAndReturn", duration: 4,
                       events: (0..<6).flatMap { tap(.delete, "\u{7f}", at: 0.5 + Double($0) * 0.2) } + tap(.return, "\r", at: 2)),
        GoldenScenario(name: "shortcutHold", duration: 3, events: [
            flags(.command, down: true, [.command], at: 0.5),
            (0.7, .key(KeyEvent(kind: .down, code: .c, characters: "c", modifiers: [.command], time: 0.7))),
            (0.8, .key(KeyEvent(kind: .up, code: .c, characters: "c", modifiers: [.command], time: 0.8))),
            flags(.command, down: false, [], at: 1.1),
            flags(.leftShift, down: true, [.shift], at: 1.5),
            (1.6, .key(KeyEvent(kind: .down, code: .a, isRepeat: false, characters: "A", modifiers: [.shift], time: 1.6))),
            (1.7, .key(KeyEvent(kind: .down, code: .a, isRepeat: true, characters: "A", modifiers: [.shift], time: 1.7))),
            (1.8, .key(KeyEvent(kind: .down, code: .a, isRepeat: true, characters: "A", modifiers: [.shift], time: 1.8))),
            (2.0, .reconcile([])),
        ]),
        GoldenScenario(name: "sleepAndKeyWake", config: config { $0.sleepDelay = 12 }, duration: 24,
                       events: tap(.j, "j", at: 20)),
        GoldenScenario(name: "sleepAndPointerWake", config: config { $0.sleepDelay = 12 }, duration: 22, events: {
            (0...10).map { i in (18 + Double(i) * 0.1, GoldenEvent.pointer(CGPoint(x: 90 + Double(i) * 2, y: 50), overCat: true)) }
        }()),
        GoldenScenario(name: "napNow", duration: 7, events: [(1, .nap)]
            + (0...10).map { i in (2 + Double(i) * 0.1, GoldenEvent.pointer(CGPoint(x: 10 + Double(i) * 3, y: 160), overCat: false)) }
            + tap(.k, "k", at: 5)),
        GoldenScenario(name: "petting", duration: 8, events: strokes(from: 1, to: 5)),
        GoldenScenario(name: "secureInput", duration: 6, events: [flags(.leftShift, down: true, [.shift], at: 0.5), (1, .secure(true))]
            + every(0.25, from: 1, to: 3, .activity(any: 0, keyboard: 0)) + [(4, .secure(false))]),
        GoldenScenario(name: "breakReminder", config: config { $0.breakReminder = 3 }, duration: 40, events: {
            var out: [(t: Double, e: GoldenEvent)] = []
            var k = 0
            while 0.5 + Double(k) * 0.5 <= 6 + 1e-9 { out += tap(.a, "a", at: 0.5 + Double(k) * 0.5); k += 1 }
            return out
        }()),
        GoldenScenario(name: "drag", duration: 4, events: [(0.5, .grab(true)), (1, .dragBegan), (1.1, .grab(false)), (2.5, .dragEnded)]),
        GoldenScenario(name: "forcedWave", duration: 4, events: [(1, .force(.wave))]),
        GoldenScenario(name: "forcedWhileAsleep", config: config { $0.sleepDelay = 6 }, duration: 20, events: [
            (6.0, .force(.wave)), (10, .nap), (11, .force(.groom)), (16, .force(.wave)),
        ]),
        // Bedtime halves the idle-activity interval and the sleep delays (drowsy 30 s, asleep 60 s).
        GoldenScenario(name: "bedtimeIdle", duration: 65, fps: 10, events: [(0, .bedtime(true))]),
        // Idle actions picked while drowsy (sleepy weighting): drowsy from 40 s, asleep at 80 s.
        GoldenScenario(name: "drowsyActions", config: config { $0.sleepDelay = 80 }, duration: 70, fps: 10),
        GoldenScenario(name: "reactionsOffPaused", config: config { $0.reactionsEnabled = false; $0.mirroringPaused = true }, duration: 4,
                       events: (0..<6).flatMap { tap(.delete, "\u{7f}", at: 0.5 + Double($0) * 0.2) } + type("abc", from: 2, every: 0.15)),
        // A key lands during the first idle activity (tailCurl, 4.0–6.4 s); strokes land during the second (stretch, from 17.13 s).
        GoldenScenario(name: "interruptions", duration: 30,
                       events: tap(.a, "a", at: 5) + strokes(from: 17.5, to: 17.5 + 2)
                           + tap(.j, "j", at: 17.5 + 2.5)),
        GoldenScenario(name: "togglesMidState", config: config { $0.sleepDelay = 10 }, duration: 16,
                       events: strokes(from: 1, to: 3) + [(2, .reduceMotion(true)), (4, .bedtime(true)), (12, .reduceMotion(false))]),
        GoldenScenario(name: "idleLong", duration: 40),
        GoldenScenario(name: "resetTransient", duration: 2,
                       events: [flags(.leftShift, down: true, [.shift], at: 0.5), (1, .resetTransient)]),
    ]
}

/// Plays a scenario and writes one canonical line per tick (see the plan's Task 1 for the format).
enum GoldenRunner {
    static func num(_ v: Double) -> String { String(format: "%.17g", v) }
    static func num(_ v: CGFloat) -> String { num(Double(v)) }

    static func trace(_ s: GoldenScenario) -> String {
        let cat = Cat(geometry: .make(.ansi), config: s.config, seed: 42, start: 0)
        let events = s.events.enumerated().sorted { ($0.element.t, $0.offset) < ($1.element.t, $1.offset) }.map(\.element)
        var next = 0
        var lines: [String] = []
        var k = 0
        while Double(k) / s.fps <= s.duration + 1e-9 {
            let t = Double(k) / s.fps
            while next < events.count, events[next].t <= t + 1e-9 {
                apply(events[next].e, at: events[next].t, cat: cat)
                next += 1
            }
            lines.append(line(t: t, frame: cat.step(dt: 1 / s.fps, now: t)))
            k += 1
        }
        return lines.joined(separator: "\n")
    }

    static func apply(_ e: GoldenEvent, at t: Double, cat: Cat) {
        switch e {
        case .key(let k): cat.receive(KeyInput(k), at: k.time)
        case let .pointer(p, overCat): cat.receive(PointerMoved(point: p, overCat: overCat), at: t)
        case let .activity(any, keyboard): cat.receive(ActivityReport(sinceAnyInput: any, sinceKeyboard: keyboard), at: t)
        case .secure(let on): cat.receive(SecureInputChanged(on: on), at: t)
        case .bedtime(let on): cat.receive(BedtimeChanged(on: on), at: t)
        case .nap: cat.receive(NapRequested(), at: t)
        case .dragBegan: cat.receive(DragBegan(), at: t)
        case .dragEnded: cat.receive(DragEnded(), at: t)
        case .force(let a): cat.receive(ActivityRequested(activity: a), at: t)
        case .reconcile(let m): cat.receive(ModifiersReported(modifiers: m), at: t)
        case .resetTransient: cat.receive(TransientInputReset(), at: t)
        case .grab(let on): cat.anticipatingGrab = on
        case .reduceMotion(let on): cat.reduceMotion = on
        case .stimulus(let s): cat.receive(s, at: t)
        case .config(let c): cat.brain.config = c
        }
    }

    static func line(t: Double, frame: CatFrame) -> String {
        let out = frame.output, pose = frame.pose
        var tok: [String] = [num(t), String(describing: out.mode), out.startedActivity?.name ?? "-"]
        tok.append(out.gestures.isEmpty ? "-" : out.gestures.map { String(describing: $0) }.joined(separator: ","))
        if out.pawCommands.isEmpty { tok.append("-") }
        for c in out.pawCommands {
            switch c {
            case let .press(paw, target, hold, isReturn, code):
                tok += ["press", paw == .left ? "L" : "R", num(target.x), num(target.y), hold ? "1" : "0", isReturn ? "1" : "0", String(code)]
            case let .release(paw, code):
                tok += ["release", paw == .left ? "L" : "R", String(code)]
            }
        }
        switch out.gaze {
        case .keyboard(let p): tok += ["keyboard", num(p.x), num(p.y)]
        case .pointer(let p): tok += ["pointer", num(p.x), num(p.y)]
        case .user: tok.append("user")
        case .none: tok.append("none")
        }
        tok += [out.inZone ? "1" : "0", out.purring ? "1" : "0"]
        for k in GoldenFormat.columns { tok.append(num(pose[keyPath: k])) }
        for pp in [pose.pawL, pose.pawR] {
            tok += [num(pp.target.x), num(pp.target.y), num(pp.shoulder.x), num(pp.shoulder.y),
                    num(pp.elbow.x), num(pp.elbow.y), num(pp.press)]
        }
        tok += pose.tailAngles.map { num($0) }
        tok.append(pose.zzz ? "1" : "0")
        tok.append(frame.pressedKeys.isEmpty ? "-" : frame.pressedKeys.map { String($0) }.joined(separator: ","))
        tok.append(frame.landedKeys.isEmpty ? "-" : frame.landedKeys.map { String($0) }.joined(separator: ","))
        for (name, k) in GoldenFormat.added where pose[keyPath: k] != 0 { tok += [name, num(pose[keyPath: k])] }
        return tok.joined(separator: " ")
    }
}

/// The golden trace's pose columns. `columns` were frozen with the fixtures; a pose channel added
/// later goes in `added` (one line): it's written at the end of the line as `name value`, only while
/// non-zero, so the fixtures recorded before it stay byte-identical.
enum GoldenFormat {
    nonisolated(unsafe) static let columns: [WritableKeyPath<Pose, CGFloat>] = [
        \.bodyLean, \.bodyLift, \.bodySquash, \.breath,
        \.headOffset.dx, \.headOffset.dy, \.headTilt, \.earL, \.earR,
        \.eyeOpen, \.pupil, \.gaze.dx, \.gaze.dy, \.mouthOpen, \.tongue, \.whiskers, \.lidTilt, \.eyeSmile, \.pawScale,
        \.shoulderLift, \.tailBase, \.tailCurl, \.coverEyes, \.tailTuck,
    ]
    nonisolated(unsafe) static let added: [(name: String, key: WritableKeyPath<Pose, CGFloat>)] = [
        ("duck", \.duck),
    ]
}
