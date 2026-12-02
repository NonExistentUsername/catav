import CoreGraphics
import Foundation

/// A scene a module plays in Settings so the person can see a behavior without waiting for its
/// moment: a setup on top of their options, scripted steps, a skip over the wait, and what the
/// scene must show (held by the catalog-wide contract test).
///
/// Times are scene seconds: the scene starts at 0, the stage shows it from `skip` to
/// `skip + length`, and then the cat carries on as itself.
public struct BehaviorPreview: Sendable, Identifiable {
    /// Unique within its module.
    public let id: String
    public let title: String
    /// When it happens in real life, one line.
    public let when: String
    /// Changes to the sandbox config, applied on top of the person's options.
    public let setup: @Sendable (inout BrainConfig) -> Void
    /// Scene seconds run fast and unshown before the stage shows the scene (at most 15 minutes).
    public let skip: TimeInterval
    public let steps: [PreviewStep]
    /// Seconds shown after the skip.
    public let length: TimeInterval
    /// What the scene reaches, in order, within `skip + length`.
    public let shows: [PreviewTarget]

    public init(id: String, title: String, when: String, setup: @escaping @Sendable (inout BrainConfig) -> Void = { _ in },
                skip: TimeInterval = 0, steps: [PreviewStep] = [], length: TimeInterval, shows: [PreviewTarget]) {
        self.id = id
        self.title = title
        self.when = when
        self.setup = setup
        self.skip = skip
        self.steps = steps
        self.length = length
        self.shows = shows
    }

    /// The longest skip a preview may ask for.
    public static let maxSkip: TimeInterval = 15 * 60
}

/// One scripted thing that happens to the preview cat, at a scene time.
public struct PreviewStep: Sendable {
    public enum Event: Sendable {
        case stimulus(any Stimulus)
        /// Goes through the view's keyboard entry point (key pop-ups included).
        case key(KeyEvent)
        /// A pointer position in canvas units, or `nil` when it leaves the cat.
        case pointer(CGPoint?)
    }

    public let at: TimeInterval
    public let event: Event

    public init(at: TimeInterval, _ event: Event) {
        self.at = at
        self.event = event
    }

    public static func send(_ stimulus: any Stimulus, at t: TimeInterval) -> PreviewStep {
        PreviewStep(at: t, .stimulus(stimulus))
    }

    /// Plays `activity` now.
    public static func play(_ activity: Activity, at t: TimeInterval) -> PreviewStep {
        send(ActivityRequested(activity: activity), at: t)
    }

    /// A press: down at `t`, up 0.07 s later.
    public static func key(_ code: KeyCode, _ characters: String = "", at t: TimeInterval) -> [PreviewStep] {
        [PreviewStep(at: t, .key(KeyEvent(kind: .down, code: code, characters: characters, time: t))),
         PreviewStep(at: t + 0.07, .key(KeyEvent(kind: .up, code: code, characters: characters, time: t + 0.07)))]
    }

    /// Types `text` (US keys), one character every `every` seconds from `from`; characters with no
    /// key are skipped (their time still passes).
    public static func type(_ text: String, from: TimeInterval, every: TimeInterval) -> [PreviewStep] {
        var out: [PreviewStep] = []
        var t = from
        for ch in text {
            if let code = DemoKeys.code(for: ch) { out += key(code, String(ch), at: t) }
            t += every
        }
        return out
    }

    /// Strokes the head: the pointer goes back and forth over it from `from`, then leaves at `to`.
    public static func strokes(from: TimeInterval, to: TimeInterval) -> [PreviewStep] {
        var out: [PreviewStep] = []
        var t = from, i = 0
        while t < to {
            out.append(PreviewStep(at: t, .pointer(CGPoint(x: i % 2 == 0 ? 86 : 114, y: 52))))
            t += 0.14
            i += 1
        }
        out.append(PreviewStep(at: to, .pointer(nil)))
        return out
    }
}

/// Something a preview must show: met by one frame's brain output.
public struct PreviewTarget: Sendable, CustomStringConvertible {
    public let description: String
    public let isMet: @Sendable (BrainOutput) -> Bool

    public init(_ description: String, isMet: @escaping @Sendable (BrainOutput) -> Bool) {
        self.description = description
        self.isMet = isMet
    }

    public static func mode(_ mode: Mode) -> PreviewTarget {
        PreviewTarget("mode \(mode)") { $0.mode == mode }
    }

    /// The activity starts.
    public static func activity(_ activity: Activity) -> PreviewTarget {
        PreviewTarget("activity \(activity.name)") { $0.startedActivity == activity }
    }

    public static func gesture(_ gesture: Gesture) -> PreviewTarget {
        PreviewTarget("gesture \(gesture.name)") { $0.gestures.contains(gesture) }
    }

    /// The prop is out; with `fill`, only while its fill is in that range (some props use their
    /// fill for other values, so none is required by default).
    public static func prop(_ id: PropID, fill: ClosedRange<Double>? = nil) -> PreviewTarget {
        PreviewTarget(fill.map { "prop \(id) fill \($0)" } ?? "prop \(id)") { out in
            out.props.contains { $0.id == id && (fill?.contains($0.fill) ?? true) }
        }
    }

    public static let inZone = PreviewTarget("in the zone") { $0.inZone }
}
