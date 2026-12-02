import Foundation

/// Which kinds of apps are playing sound, as the app's sensor sees them: booleans only (no app names,
/// no audio ever reaches the cat).
public struct AudioActivity: Equatable, Sendable {
    public var musicApp: Bool
    public var browser: Bool
    public var microphone: Bool
    public init(musicApp: Bool, browser: Bool, microphone: Bool) {
        self.musicApp = musicApp
        self.browser = browser
        self.microphone = microphone
    }
    public static let none = AudioActivity(musicApp: false, browser: false, microphone: false)

    /// Known music players, matched by bundle identifier.
    public static let musicApps: Set<String> = [
        "com.apple.Music", "com.spotify.client", "com.tidal.desktop", "com.deezer.deezer-desktop", "com.amazon.music",
        "tv.plex.plexamp", "com.swinsian.Swinsian", "co.brushedtype.doppler-macos", "com.coppertino.Vox",
    ]
    /// Web browsers, matched by prefix so their helper processes count (Safari plays through WebKit's).
    public static let browserPrefixes: [String] = [
        "com.apple.Safari", "com.apple.WebKit.GPU", "com.google.Chrome", "company.thebrowser.Browser", "org.mozilla.firefox",
        "com.microsoft.edgemac", "com.brave.Browser", "com.operasoftware.Opera", "com.vivaldi.Vivaldi", "com.kagi.kagimacOS",
    ]

    /// From the processes using audio now: which are playing sound, and whether any is using the
    /// microphone. `own` (Catav itself: the purr) is left out.
    public static func classify(_ processes: [(bundleID: String, output: Bool, input: Bool)], own: String) -> AudioActivity {
        var a = AudioActivity.none
        for p in processes where p.bundleID != own {
            if p.input { a.microphone = true }
            guard p.output else { continue }
            if musicApps.contains(p.bundleID) { a.musicApp = true }
            if browserPrefixes.contains(where: { p.bundleID.hasPrefix($0) }) { a.browser = true }
        }
        return a
    }
}

/// What's playing changed. Sent by the app on a change, only while the feature is on and the cat is
/// on screen.
public struct AudioActivityChanged: Stimulus, Equatable {
    public var activity: AudioActivity
    public init(activity: AudioActivity) { self.activity = activity }
}

/// Music is playing (since when), from the audio activity, the video sensor (Popcorn's fact) and the
/// microphone: a music app always counts; a browser only with no video and no call.
public struct Music: Fact, Equatable {
    public var activity = AudioActivity.none
    public var since: TimeInterval?
    public static let initial = Music()
    /// How long music plays before the cat joins in.
    public static let settle: TimeInterval = 5

    public func playing(at t: TimeInterval) -> Bool { since.map { t - $0 >= Self.settle } ?? false }
}

/// Keeps `Music`, re-checking each tick (a video can start or stop without a new audio reading).
public struct MusicProjection: Projection {
    public init() {}
    public func receive(_ stimulus: any Stimulus, _ facts: inout BrainFacts, at t: TimeInterval) {
        guard let s = stimulus as? AudioActivityChanged else { return }
        facts[Music.self].activity = s.activity
        update(&facts, at: t)
    }
    public func tick(_ facts: inout BrainFacts, at t: TimeInterval) { update(&facts, at: t) }

    private func update(_ facts: inout BrainFacts, at t: TimeInterval) {
        var m = facts[Music.self]
        let a = m.activity
        let on = a.musicApp || (a.browser && !a.microphone && !facts[Popcorn.self].videoOn)
        if on, m.since == nil { m.since = t } else if !on { m.since = nil }
        if m != facts[Music.self] { facts[Music.self] = m }
    }
}
