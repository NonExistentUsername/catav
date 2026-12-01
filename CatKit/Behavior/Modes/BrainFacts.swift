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

/// A typed fact a module keeps on `BrainFacts` without editing it.
public protocol Fact: Sendable {
    static var initial: Self { get }
}

/// Everything the brain knows about the world and itself. Projections keep it current; conditions
/// and brain strategies read it.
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
    /// Modules that want a sleeping cat up for something of their own (a routine, the New Year
    /// countdown). A call doesn't pick a mode: while any call stands, sleep is held only at `.rest`,
    /// so the caller's own mode, ranked above it, takes over (as would any other mode above `.rest`
    /// that holds then). Nap Now outranks every call. A module adds its id from its projection while
    /// it needs the cat and removes it after; the brain drops the calls of switched-off modules.
    public var wakeCalls: Set<ModuleID> = []
    public var config: BrainConfig
    public var activity: ActivityClock
    /// How many ambient reactions the cat may still play (see `AttentionBudget`).
    public var attention = AttentionBudget()
    public var breaks = BreakReminder()
    /// Typing speed and moods (in the zone, delete spree); timestamps only.
    public var metrics = TypingMetrics()
    /// True on the tick a delete spree begins (noticed only while reactions are on).
    public var deleteSpreeBegan = false
    @usableFromInline var modules: [ObjectIdentifier: any Fact] = [:]

    /// A module's own fact; `F.initial` until it is set.
    @inlinable
    public subscript<F: Fact>(_ type: F.Type) -> F {
        get { modules[ObjectIdentifier(type)] as? F ?? .initial }
        set { modules[ObjectIdentifier(type)] = newValue }
    }

    public init(config: BrainConfig, start: TimeInterval) {
        self.config = config
        now = start
        lastInputAt = start
        activity = ActivityClock(nextActivityAt: start + 4)
    }
}
