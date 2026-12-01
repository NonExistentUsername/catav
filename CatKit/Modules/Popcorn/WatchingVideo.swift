import Foundation

/// A viewing session has settled in (a few seconds of video, gaps allowed), and the person hasn't
/// asked for a nap (Nap Now wins over watching).
public struct WatchingVideo: Condition {
    public init() {}
    public func holds(_ f: BrainFacts, at t: TimeInterval) -> Bool { f.napAt == nil && f[Popcorn.self].settled(at: t) }
}
