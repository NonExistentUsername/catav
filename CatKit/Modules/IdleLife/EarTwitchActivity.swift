import CoreGraphics
import Foundation

public extension Activity {
    /// One ear flicks.
    static let earTwitch = Activity(name: "earTwitch", weight: 3, sleepyWeight: 3,
                                    clip: ClipSpec("earTwitch", mirrorsRandomly: true) { a in
        return Clip(duration: 0.5, keys: [
            ClipKey(0),
            ClipKey(0.07, [.earL: 0.45]),
            ClipKey(0.18, [.earL: -0.12]),
            ClipKey(0.32, [.earL: 0.1]),
            ClipKey(0.5),
        ])
    })
}
