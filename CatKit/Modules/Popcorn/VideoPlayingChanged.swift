import Foundation

/// A video started or stopped playing on the person's screen. Only yes or no: never which app or
/// what is on screen.
public struct VideoPlayingChanged: Stimulus, Equatable {
    public var on: Bool
    public init(on: Bool) { self.on = on }
}
