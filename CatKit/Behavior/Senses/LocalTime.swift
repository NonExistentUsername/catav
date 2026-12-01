import Foundation

/// The Mac's local date and time, as numbers only (for seasonal touches). Sent by the app with its
/// regular activity poll.
public struct LocalTime: Stimulus, Equatable {
    public var month: Int
    public var day: Int
    public var secondsIntoDay: Double
    /// The Mac's region is south of the equator (winter in June–August).
    public var southern: Bool

    public init(month: Int, day: Int, secondsIntoDay: Double, southern: Bool) {
        self.month = month
        self.day = day
        self.secondsIntoDay = secondsIntoDay
        self.southern = southern
    }
}
