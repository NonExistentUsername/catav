import CoreGraphics
import Foundation

/// No enter/exit effects; forced actions play as requested.
public struct NoLifecycle: StateLifecycle {
    public init() {}
}

// MARK: - Idle actions

/// Starts a weighted-random idle action whenever the cat is free and the next one is due.
public struct SpontaneousIdleActions: IdleActionStrategy {
    /// Prefer sleepy actions (more yawns) regardless of bedtime.
    public var alwaysSleepy: Bool
    public init(alwaysSleepy: Bool) { self.alwaysSleepy = alwaysSleepy }
    public var cancelsCurrentAction: Bool { false }

    public func tick(_ clock: inout IdleClock, scheduler: inout IdleScheduler, facts: BrainFacts, at t: TimeInterval) -> IdleAction? {
        guard t >= clock.actionUntil, t >= clock.nextActionAt else { return nil }
        let a = scheduler.next(sleepy: alwaysSleepy || facts.bedtime)
        clock.actionUntil = t + a.duration
        clock.nextActionAt = clock.actionUntil + scheduler.interval(bedtime: facts.bedtime)
        return a
    }
}

/// Busy: no idle actions, and the next one is pushed out so a backlog doesn't fire later.
public struct HoldOffIdleActions: IdleActionStrategy {
    public var cancelsCurrent: Bool
    public init(cancelsCurrent: Bool) { self.cancelsCurrent = cancelsCurrent }
    public var cancelsCurrentAction: Bool { cancelsCurrent }

    public func tick(_ clock: inout IdleClock, scheduler: inout IdleScheduler, facts: BrainFacts, at t: TimeInterval) -> IdleAction? {
        clock.nextActionAt = max(clock.nextActionAt, t + 4)
        return nil
    }
}

/// Neither starts nor postpones idle actions (petting).
public struct PausedIdleActions: IdleActionStrategy {
    public init() {}
    public var cancelsCurrentAction: Bool { false }
    public func tick(_ clock: inout IdleClock, scheduler: inout IdleScheduler, facts: BrainFacts, at t: TimeInterval) -> IdleAction? { nil }
}

// MARK: - Gaze

/// Watches the last key pressed.
public struct LookAtLastKey: GazeStrategy {
    public init() {}
    public func gaze(_ facts: BrainFacts) -> Gaze { facts.lastGazeTarget.map(Gaze.keyboard) ?? .none }
}

/// Follows the mouse pointer.
public struct FollowPointer: GazeStrategy {
    public init() {}
    public func gaze(_ facts: BrainFacts) -> Gaze { facts.lastPointer.map(Gaze.pointer) ?? .none }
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
