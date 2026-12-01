import Foundation

/// The Mac's sound started or stopped going to headphones. Only yes or no: never which device.
public struct HeadphonesChanged: Stimulus, Equatable {
    public var on: Bool
    public init(on: Bool) { self.on = on }
}
