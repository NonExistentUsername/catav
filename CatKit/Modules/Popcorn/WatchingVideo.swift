import Foundation

/// A viewing session has settled in (a few seconds of video, gaps allowed). Nap Now outranks it
/// by priority, so this needn't check.
public struct WatchingVideo: Condition {
    public init() {}
    public func holds(_ f: BrainFacts, at t: TimeInterval) -> Bool { f[Popcorn.self].settled(at: t) }
}
