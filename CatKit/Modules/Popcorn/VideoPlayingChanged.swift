import Foundation

/// A video started or stopped playing on the person's screen. Only yes or no: never which app or
/// what is on screen.
public struct VideoPlayingChanged: Stimulus, Equatable {
    public var on: Bool
    public init(on: Bool) { self.on = on }
}

/// The person turned popcorn off in Settings: the viewing session ends now, no 20 s grace.
public struct PopcornSwitchedOff: Stimulus, Equatable {
    public init() {}
}
