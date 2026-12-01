import CoreGraphics
import Foundation

/// No enter/exit effects; forced activities play as requested.
public struct NoLifecycle: ModeLifecycle {
    public init() {}
}

// MARK: - Idle activities

/// Starts a weighted-random activity whenever the cat is free and the next one is due. With nothing
/// to pick (Idle life off) the clock stays as it is, so one starts as soon as there is.
public struct SpontaneousActivities: ActivityStrategy {
    /// Prefer sleepy activities (more yawns) regardless of bedtime.
    public var alwaysSleepy: Bool
    public init(alwaysSleepy: Bool) { self.alwaysSleepy = alwaysSleepy }
    public var cancelsCurrentActivity: Bool { false }

    public func tick(_ clock: inout ActivityClock, picker: inout ActivityPicker, facts: BrainFacts, at t: TimeInterval) -> Activity? {
        guard t >= clock.activityUntil, t >= clock.nextActivityAt,
              let a = picker.next(sleepy: alwaysSleepy || facts.bedtime) else { return nil }
        clock.activityUntil = t + a.duration
        clock.nextActivityAt = clock.activityUntil + picker.interval(bedtime: facts.bedtime)
        return a
    }
}

/// Busy: no activities, and the next one is pushed out so a backlog doesn't fire later.
public struct HoldOffActivities: ActivityStrategy {
    public var cancelsCurrent: Bool
    public init(cancelsCurrent: Bool) { self.cancelsCurrent = cancelsCurrent }
    public var cancelsCurrentActivity: Bool { cancelsCurrent }

    public func tick(_ clock: inout ActivityClock, picker: inout ActivityPicker, facts: BrainFacts, at t: TimeInterval) -> Activity? {
        clock.nextActivityAt = max(clock.nextActivityAt, t + 4)
        return nil
    }
}

/// Neither starts nor postpones activities (petting).
public struct PausedActivities: ActivityStrategy {
    public init() {}
    public var cancelsCurrentActivity: Bool { false }
    public func tick(_ clock: inout ActivityClock, picker: inout ActivityPicker, facts: BrainFacts, at t: TimeInterval) -> Activity? { nil }
}

// MARK: - Gaze

/// Watches the last key pressed.
public struct LookAtLastKey: GazeStrategy {
    public init() {}
    public func gaze(_ facts: BrainFacts) -> Gaze { facts.lastGazeTarget.map(Gaze.keyboard) ?? .none }
}

/// Follows the mouse pointer; with Idle life off, looks ahead.
public struct FollowPointer: GazeStrategy {
    public init() {}
    public func gaze(_ facts: BrainFacts) -> Gaze {
        guard facts.config.modules.isOn(IdleLifeModule()) else { return .none }
        return facts.lastPointer.map(Gaze.pointer) ?? .none
    }
}

/// Looks out of the screen at the person.
public struct LookAtUser: GazeStrategy {
    public init() {}
    public func gaze(_ facts: BrainFacts) -> Gaze { .user }
}

public struct LookNowhere: GazeStrategy {
    public init() {}
    public func gaze(_ facts: BrainFacts) -> Gaze { .none }
}

// MARK: - Pose

/// Sitting upright, paws on the keyboard's top edge.
public struct NeutralPose: PoseStrategy {
    public init() {}
    public func basePose(_ ctx: PoseContext) -> (pose: Pose, paws: [Paw: CGPoint]) {
        (Pose(layout: ctx.layout), [.left: ctx.layout.restPawL, .right: ctx.layout.restPawR])
    }
}
