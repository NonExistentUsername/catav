import Foundation

/// Decides "a video is playing" from which processes ask macOS to keep the display awake. Video
/// players and browsers do while a video plays; so do calls and presentations, which are ignored.
public enum VideoDetection {
    /// The assertion types that keep the display awake.
    public static let displayAwakeTypes: Set<String> = ["PreventUserIdleDisplaySleep", "NoDisplaySleepAssertion"]

    /// Video calls and presentations keep the display awake too; they aren't movies.
    public static let ignoredBundleIDs: Set<String> = [
        "us.zoom.xos",                                    // Zoom
        "com.apple.FaceTime",                             // FaceTime
        "com.microsoft.teams", "com.microsoft.teams2",    // Microsoft Teams
        "com.cisco.webexmeetingsapp", "Cisco-Systems.Spark",   // Webex
        "com.tinyspeck.slackmacgap",                      // Slack
        "com.hnc.Discord",                                // Discord
        "com.apple.iWork.Keynote",                        // Keynote
        "com.microsoft.Powerpoint",                       // PowerPoint
    ]

    /// `assertions`: assertion types held, by process id. A process with no known bundle (a
    /// browser's media helper) counts.
    public static func isWatching(assertions: [Int32: [String]], ownPID: Int32, bundleID: (Int32) -> String?) -> Bool {
        assertions.contains { pid, types in
            guard pid != ownPID, types.contains(where: displayAwakeTypes.contains) else { return false }
            return !(bundleID(pid).map(ignoredBundleIDs.contains) ?? false)
        }
    }
}
