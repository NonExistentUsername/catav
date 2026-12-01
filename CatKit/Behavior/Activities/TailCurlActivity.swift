import CoreGraphics
import Foundation

public extension Activity {
    /// The tail curls in, then flicks back out.
    static let tailCurl = Activity(name: "tailCurl", duration: 2.4, weight: 2, sleepyWeight: 2, clip: .tailCurl)
}

public extension ClipID {
    static let tailCurl = ClipID("tailCurl")
}

public extension ClipSpec {
    /// The tail curls in, then flicks back out.
    static let tailCurl = ClipSpec(.tailCurl) { a in
        let id = ClipID.tailCurl
        return Clip(id: id, duration: 2.4, keys: [
            ClipKey(0),
            ClipKey(0.7, [.tailBase: -0.45, .tailCurl: -0.9]),
            ClipKey(1.4, [.tailBase: -0.45, .tailCurl: -0.9]),
            ClipKey(1.9, [.tailBase: 0.08, .tailCurl: 0.25]),
            ClipKey(2.4),
        ], loops: false)
    }
}
