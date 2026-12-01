import CoreGraphics
import Foundation

// MARK: - Transitions

/// The condition of one transition. May update facts where the behavior needs it (nap expiry,
/// break-reminder timing), exactly as the transition order reaches it.
public protocol TransitionGuard: Sendable {
    func holds(_ facts: inout BrainFacts, at t: TimeInterval) -> Bool
}

// MARK: - Brain strategies

/// Side effects a state asks the brain to perform when it is entered or left.
public enum BrainEffect: Sendable, Equatable {
    /// Emit a reaction before any other this tick.
    case reactFirst(Reaction)
    case cancelCurrentAction
    case releaseAllHolds
    case rescheduleIdleActions
}

/// What happens on entering and leaving a state, and how it treats a forced (requested) action.
public protocol StateLifecycle: Sendable {
    func didEnter(from previous: CatMood, _ facts: inout BrainFacts, at t: TimeInterval) -> [BrainEffect]
    func willExit(to next: CatMood, _ facts: inout BrainFacts, at t: TimeInterval) -> [BrainEffect]
    /// A state to switch to when an action is forced while in this state, if any.
    func redirect(forced action: IdleAction, _ facts: inout BrainFacts) -> CatMood?
}

public extension StateLifecycle {
    func didEnter(from previous: CatMood, _ facts: inout BrainFacts, at t: TimeInterval) -> [BrainEffect] { [] }
    func willExit(to next: CatMood, _ facts: inout BrainFacts, at t: TimeInterval) -> [BrainEffect] { [] }
    func redirect(forced action: IdleAction, _ facts: inout BrainFacts) -> CatMood? { nil }
}

/// When spontaneous idle actions (grooming, yawns, …) may start.
public protocol IdleActionStrategy: Sendable {
    /// Ends the current action every tick the state is active.
    var cancelsCurrentAction: Bool { get }
    /// Called on ticks without a forced action; returns an action to start, if any.
    func tick(_ clock: inout IdleClock, scheduler: inout IdleScheduler, facts: BrainFacts, at t: TimeInterval) -> IdleAction?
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

/// The state's resting pose and where free paws go (springs smooth toward it).
public protocol PoseStrategy: Sendable {
    func basePose(_ ctx: PoseContext) -> (pose: Pose, paws: [Paw: CGPoint])
}

/// The state's procedural life: breathing, blinks, sleep details, smoothing speeds, extras.
public struct LifeProfile: Sendable, Equatable {
    public var breathScale: CGFloat = 1
    public var breathPeriod: CGFloat = 3.0
    /// Occasional deep sighs and ear flicks.
    public var sleepDetails = false
    public var blinks = true
    public var eyeHalfLife: CGFloat = 0.07
    public var bodyHalfLife: CGFloat = 0.14
    public var freePawHalfLife: CGFloat = 0.1
    public var tailSway: CGFloat = 0.11
    /// The fast whisker tremble that carries a purr.
    public var purrTremble = false
    public var kneadAfter: TimeInterval?
    public var zzzAfter: TimeInterval?
    /// Ears perk and eyes widen while ⌥ is held over the cat.
    public var anticipatesGrab = true

    public init(breathScale: CGFloat = 1, breathPeriod: CGFloat = 3.0, sleepDetails: Bool = false, blinks: Bool = true,
                eyeHalfLife: CGFloat = 0.07, bodyHalfLife: CGFloat = 0.14, freePawHalfLife: CGFloat = 0.1,
                tailSway: CGFloat = 0.11, purrTremble: Bool = false, kneadAfter: TimeInterval? = nil,
                zzzAfter: TimeInterval? = nil, anticipatesGrab: Bool = true) {
        self.breathScale = breathScale
        self.breathPeriod = breathPeriod
        self.sleepDetails = sleepDetails
        self.blinks = blinks
        self.eyeHalfLife = eyeHalfLife
        self.bodyHalfLife = bodyHalfLife
        self.freePawHalfLife = freePawHalfLife
        self.tailSway = tailSway
        self.purrTremble = purrTremble
        self.kneadAfter = kneadAfter
        self.zzzAfter = zzzAfter
        self.anticipatesGrab = anticipatesGrab
    }
}

/// Clips started or cleared when the state is entered or left.
public struct AnimationLifecycle: Sendable, Equatable {
    /// Entering ends running idle actions and kneading.
    public var clearsIdleClipsOnEnter = false
    public var clipOnEnter: ClipID?
    public var clipsClearedOnExit: [ClipID] = []

    public init(clearsIdleClipsOnEnter: Bool = false, clipOnEnter: ClipID? = nil, clipsClearedOnExit: [ClipID] = []) {
        self.clearsIdleClipsOnEnter = clearsIdleClipsOnEnter
        self.clipOnEnter = clipOnEnter
        self.clipsClearedOnExit = clipsClearedOnExit
    }
}

// MARK: - Presentation

/// How often the cat redraws in this state.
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
