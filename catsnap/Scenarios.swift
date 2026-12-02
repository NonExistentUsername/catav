import AppKit
import CatKit

/// Something that happens to the cat during a scene.
enum Ev: Sendable {
    case key(KeyEvent), play(Activity), pointer(CGPoint), secure(Bool), activity, video(Bool), headphones(Bool), localTime(month: Int, day: Int),
         clock(month: Int, day: Int, seconds: Double)

    @MainActor func apply(_ v: CatView) {
        switch self {
        case .key(let e): v.handle(e)
        case .play(let a): v.receive(ActivityRequested(activity: a))
        case .pointer(let p): v.pointer(canvas: p)
        case .secure(let on): v.receive(SecureInputChanged(on: on))
        case .activity: v.receive(ActivityReport(sinceAnyInput: 0, sinceKeyboard: 0))
        case .video(let on): v.receive(VideoPlayingChanged(on: on))
        case .headphones(let on): v.receive(HeadphonesChanged(on: on))
        case .localTime(let month, let day): v.receive(LocalTime(month: month, day: day, secondsIntoDay: 43200, southern: false))
        case .clock(let month, let day, let seconds): v.receive(LocalTime(month: month, day: day, secondsIntoDay: seconds, southern: false))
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
        if name.hasPrefix("action:"), let a = BehaviorCatalog.standard.activities.first(where: { $0.name == String(name.dropFirst(7)) }) {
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
        case "popcorn":   // the bucket pops in, then the first bites (the video covers the bites)
            return Scenario(name: name, events: [(0.5, .video(true))],
                            captures: [3.2, 3.5, 3.6, 3.7, 3.8, 4.2] + stride(30.5, 32.1, 0.2), fps: 30)
        case "popcornRefill":   // a refill: down behind the keyboard, back up full
            return Scenario(name: name, events: [(0.5, .video(true)), (6, .play(.refillPopcorn))],
                            captures: stride(5.9, 7.3, 0.1), fps: 30)
        case "headphones", "headphonesThemed":   // on while idle (the put-on gesture), then off (lift and fade)
            return Scenario(name: name, events: [(1, .headphones(true)), (3, .headphones(false))],
                            captures: stride(0.9, 2.1, 0.1) + stride(3.0, 3.4, 0.1), fps: 30,
                            theme: name == "headphonesThemed" ? CatTheme(accessory: .headphones) : nil)
        case "tea":   // a winter date: the mug pops in, then the first sip (the video covers the sip)
            return Scenario(name: name, events: [(0.1, .localTime(month: 12, day: 15)), (0.5, .video(true))],
                            captures: [3.2, 3.5, 3.6, 3.7, 3.8, 4.2] + stride(30.5, 32.7, 0.15), fps: 30)
        case "teaRefill":   // a refill: down behind the keyboard, back up full
            return Scenario(name: name, events: [(0.1, .localTime(month: 12, day: 15)), (0.5, .video(true)),
                                                 (6, .play(.refillTea))],
                            captures: stride(5.9, 7.3, 0.1), fps: 30)
        case "christmas":   // Christmas Eve: the hat pops on, snow falls and settles
            return Scenario(name: name, events: [(0.1, .localTime(month: 12, day: 24))],
                            captures: [0.3, 0.45, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0], fps: 30)
        case "christmasShake":   // the ear caps fill over 10 minutes, then the cat shakes them off
            var c = BrainConfig()
            c.sleepDelay = 900
            c.modules[ChristmasModule.when] = 2
            return Scenario(name: name, captures: [599.5, 599.9] + stride(600.05, 600.65, 0.075), fps: 30, config: c)
        case "newYearFireworks":   // Dec 31 evening: a burst blooms (at 1.5 s), the cat glances up
            let b = FireworksSchedule.night(seed: 1231).first { $0.time > -14400 }!
            return Scenario(name: name, events: [(0.1, .clock(month: 12, day: 31, seconds: 86400 + b.time - 1.4))],
                            captures: [0.9, 1.3, 1.6, 1.9, 2.3, 2.8, 3.3, 3.9], fps: 30, config: { var c = BrainConfig(); c.sleepDelay = 900; return c }())
        case "newYearFinale":   // the last seconds of the year and the first of the next
            return Scenario(name: name, events: [(0.1, .clock(month: 12, day: 31, seconds: 86400 - 12))],
                            captures: [2.6, 7.6, 10.6, 12.2, 12.9, 13.6, 15.5, 19], fps: 30, config: { var c = BrainConfig(); c.sleepDelay = 900; return c }())
        case "holidaySeason":   // Christmas and New Year both up (Holiday season): hat, scarf, snow, garland
            var c = BrainConfig()
            c.modules[ChristmasModule.when] = 1
            c.modules[NewYearModule.when] = 1
            c.modules[NewYearModule.colors] = 1
            return Scenario(name: name, events: [(0.1, .localTime(month: 12, day: 22))], captures: [1.0, 3.0], fps: 30, config: c)
        case "routineEat":   // a meal from the bowl: looks down, munches, chews and glances up, licks its lips
            return Scenario(name: name, events: [(0.5, .play(.eatMeal))], captures: [1.3, 2.3, 4.0, 4.2, 11.0, 12.0, 28.3, 30.2],
                            fps: 30, config: { var c = BrainConfig(); c.sleepDelay = 3600; return c }())
        case "routineWash":   // a thorough wash, both sides, the chest, a slow blink
            return Scenario(name: name, events: [(0.5, .play(.wash))], captures: [1.6, 3.4, 3.8, 11.6, 13.4, 21.2, 23.3, 24.7],
                            fps: 30, config: { var c = BrainConfig(); c.sleepDelay = 3600; return c }())
        case "routineLitter":   // glances around, hops down, ear tips peek, puffs of litter, pops up proud
            return Scenario(name: name, events: [(0.5, .play(.litterTrip))], captures: [1.0, 2.3, 4.5, 5.85, 6.0, 6.2, 7.6, 12.0],
                            fps: 30, config: { var c = BrainConfig(); c.sleepDelay = 3600; return c }())
        case "backlight", "backlightLow":   // the keyboard backlight, full or at a quarter (Custom)
            var c = BrainConfig()
            c.modules[KeyboardBacklightModule.mode] = 2
            c.modules[KeyboardBacklightModule.brightness] = name == "backlight" ? 1 : 0.25
            return Scenario(name: name, events: type("glow", from: 1.5, every: 0.3), captures: [0.4, 1.0, 1.65, 2.5], fps: 30, config: c)
        case "dozing":   // after a (shortened) long stretch of typing, nodding off at the keys, then caught napping
            var c = BrainConfig()
            c.modules[DozingModule.after] = 60
            c.breakReminder = nil
            return Scenario(name: name, events: type(String(repeating: "the quick brown fox ", count: 15), from: 1, every: 0.25),
                            captures: [58, 61.5, 63, 64.5, 66, 68, 76.6, 77.2], fps: 30, config: c)
        case "newYearMidnight":   // the countdown on the number row, then the finale and the sparkler
            return Scenario(name: name, events: [(0.1, .clock(month: 12, day: 31, seconds: 86400 - 14))],
                            captures: [4.6, 8.1, 13.6, 14.6, 15.4, 16.6, 19, 22.5], fps: 30,
                            config: { var c = BrainConfig(); c.sleepDelay = 900; return c }())
        case "newYearGarland", "newYearGarlandWarm":   // Dec 28: classic chase, or warm white twinkle
            var c = BrainConfig()
            c.modules[NewYearModule.colors] = name == "newYearGarland" ? 0 : 1
            c.modules[NewYearModule.lightMode] = name == "newYearGarland" ? 4 : 2
            return Scenario(name: name, events: [(0.1, .localTime(month: 12, day: 28))],
                            captures: [0.5, 0.65, 0.8, 0.95, 1.1, 1.25, 1.4, 1.55], fps: 30, config: c)
        case "popcornEnd":   // the video stops; 20 s later the bucket slides away
            return Scenario(name: name, events: [(0.5, .video(true)), (5, .video(false))],
                            captures: stride(24.8, 25.6, 0.1), fps: 30)
        default:
            return nil
        }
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
