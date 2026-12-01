import Foundation

/// Decides "a video is playing" from which processes ask macOS to keep the display awake. Video
/// players and browsers do while a video plays; so do calls, presentations and keep-awake tools,
/// which are ignored.
public enum VideoDetection {
    /// The assertion types that keep the display awake.
    public static let displayAwakeTypes: Set<String> = ["PreventUserIdleDisplaySleep", "NoDisplaySleepAssertion"]

    /// Video calls, presentations and keep-awake tools keep the display awake too; they aren't
    /// movies. Bundle IDs, or the executable name for a process without one (`caffeinate`).
    public static let ignored: Set<String> = [
        "us.zoom.xos",                                    // Zoom
        "com.apple.FaceTime",                             // FaceTime
        "com.microsoft.teams", "com.microsoft.teams2",    // Microsoft Teams
        "com.cisco.webexmeetingsapp", "Cisco-Systems.Spark",   // Webex
        "com.tinyspeck.slackmacgap",                      // Slack
        "com.hnc.Discord",                                // Discord
        "com.apple.iWork.Keynote",                        // Keynote
        "com.microsoft.Powerpoint",                       // PowerPoint
        "caffeinate",                                     // caffeinate -d (also behind KeepingYouAwake)
        "info.marcel-dierkes.KeepingYouAwake",            // KeepingYouAwake
        "com.if.Amphetamine",                             // Amphetamine
        "com.sindresorhus.Lungo",                         // Lungo
        "com.intelliscapesolutions.caffeine",             // Caffeine
    ]

    /// `assertions`: assertion types held, by process id. `identify`: a process's bundle ID, else
    /// its executable name. A process that isn't recognized (a browser's media helper) counts.
    public static func isWatching(assertions: [Int32: [String]], ownPID: Int32, identify: (Int32) -> String?) -> Bool {
        assertions.contains { pid, types in
            guard pid != ownPID, types.contains(where: displayAwakeTypes.contains) else { return false }
            return !(identify(pid).map(ignored.contains) ?? false)
        }
    }
}
