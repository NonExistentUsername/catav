import Foundation

public extension Entry {
    /// A viewing session has settled in (a few seconds of video, gaps allowed). Nap Now outranks it
    /// by priority, so this needn't check.
    static let watchingVideo = Entry(when: When("WatchingVideo") { f, t in f[Popcorn.self].settled(at: t) },
                                     rank: .rest.above(.asleep))
}
