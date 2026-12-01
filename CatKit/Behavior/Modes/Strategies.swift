import CoreGraphics
import Foundation

// MARK: - Transitions

/// The condition of one transition. Pure: it only reads the facts.
public protocol Condition: Sendable {
    /// What the decision trace calls it. Defaults to the type's name.
    var name: String { get }
    func holds(_ facts: BrainFacts, at t: TimeInterval) -> Bool
}

public extension Condition {
    var name: String { String(describing: type(of: self)) }
}

/// A condition in one line: a name for the trace and a closure over the facts.
public struct When: Condition {
    public let name: String
    private let predicate: @Sendable (BrainFacts, TimeInterval) -> Bool

    public init(_ name: String, _ holds: @escaping @Sendable (BrainFacts, TimeInterval) -> Bool) {
        self.name = name
        self.predicate = holds
    }

    public func holds(_ facts: BrainFacts, at t: TimeInterval) -> Bool { predicate(facts, t) }
}

// MARK: - Brain strategies

/// Side effects a mode asks the brain to perform when it is entered or left.
public enum BrainEffect: Sendable, Equatable {
    /// Emit a gesture before any other this tick.
    case gestureFirst(Gesture)
    case cancelCurrentActivity
    case releaseAllHolds
    case rescheduleActivities
}

/// What happens on entering and leaving a mode, and how it treats a forced (requested) activity.
public protocol ModeLifecycle: Sendable {
    /// Every gesture its effects can play, so the catalog can check their clips.
    var gestures: [Gesture] { get }
    func didEnter(from previous: Mode, _ facts: inout BrainFacts, at t: TimeInterval) -> [BrainEffect]
    func willExit(to next: Mode, _ facts: inout BrainFacts, at t: TimeInterval) -> [BrainEffect]
    /// A mode to switch to when an activity is forced while in this mode, if any.
    func redirect(forced activity: Activity, _ facts: inout BrainFacts) -> Mode?
}

public extension ModeLifecycle {
    var gestures: [Gesture] { [] }
    func didEnter(from previous: Mode, _ facts: inout BrainFacts, at t: TimeInterval) -> [BrainEffect] { [] }
    func willExit(to next: Mode, _ facts: inout BrainFacts, at t: TimeInterval) -> [BrainEffect] { [] }
    func redirect(forced activity: Activity, _ facts: inout BrainFacts) -> Mode? { nil }
}

/// When spontaneous activities (grooming, yawns, …) may start.
public protocol ActivityStrategy: Sendable {
    /// Ends the current activity every tick the mode is active.
    var cancelsCurrentActivity: Bool { get }
    /// Called on ticks without a forced activity; returns an activity to start, if any. It only reads
    /// the facts: a count it needs (popcorn's bites) is kept by a projection, which hears each start
    /// as `ActivityStarted`.
    func tick(_ clock: inout ActivityClock, picker: inout ActivityPicker, facts: BrainFacts, at t: TimeInterval) -> Activity?
}

/// Where the cat looks.
public protocol GazeStrategy: Sendable {
    func gaze(_ facts: BrainFacts) -> Gaze
}

// MARK: - Animation strategies

public struct PoseContext: Sendable {
    public var layout: CatLayout
    public var now: TimeInterval
    public var inZone: Bool

    public init(layout: CatLayout, now: TimeInterval, inZone: Bool) {
        self.layout = layout
        self.now = now
        self.inZone = inZone
    }
}

/// The mode's resting pose and where free paws go (springs smooth toward it).
public protocol PoseStrategy: Sendable {
    func basePose(_ ctx: PoseContext) -> (pose: Pose, paws: [Paw: CGPoint])
}

/// Clips started or cleared when the mode is entered or left.
public struct AnimationLifecycle: Sendable, Equatable {
    /// Entering ends running activity clips and kneading.
    public var clearsActivityClipsOnEnter = false
    public var clipOnEnter: ClipID?
    public var clipsClearedOnExit: [ClipID] = []

    public init(clearsActivityClipsOnEnter: Bool = false, clipOnEnter: ClipID? = nil, clipsClearedOnExit: [ClipID] = []) {
        self.clearsActivityClipsOnEnter = clearsActivityClipsOnEnter
        self.clipOnEnter = clipOnEnter
        self.clipsClearedOnExit = clipsClearedOnExit
    }
}

// MARK: - Presentation

/// How often the cat redraws in this mode.
public struct FrameRatePreference: Sendable, Equatable {
    public var minimum: Float
    public var maximum: Float
    public var preferred: Float

    public init(minimum: Float, maximum: Float, preferred: Float) {
        self.minimum = minimum
        self.maximum = maximum
        self.preferred = preferred
    }

    public static let sleeping = FrameRatePreference(minimum: 8, maximum: 12, preferred: 10)
    public static let calm = FrameRatePreference(minimum: 20, maximum: 60, preferred: 30)
    public static let active = FrameRatePreference(minimum: 30, maximum: 60, preferred: 60)
}
