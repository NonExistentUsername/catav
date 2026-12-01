import CoreGraphics
import Foundation

public extension Activity {
    /// The tail curls in, then flicks back out.
    static let tailCurl = Activity(name: "tailCurl", weight: 2, sleepyWeight: 2,
                                   clip: ClipSpec("tailCurl") { a in
        return Clip(duration: 2.4, keys: [
            ClipKey(0),
            ClipKey(0.7, [.tailBase: -0.45, .tailCurl: -0.9]),
            ClipKey(1.4, [.tailBase: -0.45, .tailCurl: -0.9]),
            ClipKey(1.9, [.tailBase: 0.08, .tailCurl: 0.25]),
            ClipKey(2.4),
        ])
    })
}
