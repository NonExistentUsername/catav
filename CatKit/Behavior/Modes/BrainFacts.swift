import CoreGraphics
import Foundation

/// When the current activity ends and when the next may start.
public struct ActivityClock: Sendable, Equatable {
    public var activityUntil: TimeInterval = -.infinity
    public var nextActivityAt: TimeInterval

    public init(nextActivityAt: TimeInterval) { self.nextActivityAt = nextActivityAt }
}

/// The break reminder's session timing (continuous typing → a stretch nudge).
public struct BreakReminder: Sendable, Equatable {
    public var sessionStart: TimeInterval?
    public var nudgeStart: TimeInterval?
    public var nudgedThisSession = false

    public init() {}

    /// A key arrived at `t`; `lastKeyAt` is the previous key's time (not yet updated).
    public mutating func noteKey(at t: TimeInterval, lastKeyAt: TimeInterval) {
        if sessionStart == nil || t - lastKeyAt >= CatBrain.breakGap {
            sessionStart = t
            nudgedThisSession = false
        }
    }

    /// True while a nudge is due or showing. Starts and ends nudges as time passes.
    public mutating func update(at t: TimeInterval, lastKeyAt: TimeInterval, limit: TimeInterval?) -> Bool {
        guard let limit else { nudgeStart = nil; return false }
        if let start = nudgeStart {
            if t - start >= CatBrain.breakNudgeLength || t - lastKeyAt >= CatBrain.breakEndPause {
                nudgeStart = nil
                sessionStart = nil
                nudgedThisSession = false
                return false
            }
            return true
        }
        if let s = sessionStart, !nudgedThisSession, t - s >= limit, t - lastKeyAt < CatBrain.breakGap {
            nudgeStart = t
            nudgedThisSession = true
            return true
        }
        return false
    }
}

/// Everything the brain knows about the world and itself. Transition guards and brain strategies
/// read it (and, where today's behavior requires, update it).
public struct BrainFacts: Sendable {
    public var now: TimeInterval
    public var lastKeyAt: TimeInterval = -.infinity
    public var lastInputAt: TimeInterval
    public var lastKeyboardAt: TimeInterval = -.infinity
    public var napAt: TimeInterval?
    public var secureOn = false
    public var bedtime = false
    public var dragged = false
    public var pettingUntil: TimeInterval = -.infinity
    public var lastStrokeAt: TimeInterval = -.infinity
    public var lastPointer: CGPoint?
    public var lastGazeTarget: CGPoint?
    public var asleepSince: TimeInterval?
    public var config: BrainConfig
    public var activity: ActivityClock
    public var breaks = BreakReminder()

    public init(config: BrainConfig, start: TimeInterval) {
        self.config = config
        now = start
        lastInputAt = start
        activity = ActivityClock(nextActivityAt: start + 4)
    }
}
