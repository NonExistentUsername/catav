import CoreGraphics
import Foundation

public extension Activity {
    /// A full front stretch, paws reaching toward the viewer.
    static let stretch = Activity(name: "stretch", duration: 2.8, weight: 1, sleepyWeight: 1, clip: .stretch)
}

public extension ClipID {
    static let stretch = ClipID("stretch")
}

public extension ClipSpec {
    /// A full front stretch, paws reaching toward the viewer.
    static let stretch = ClipSpec(.stretch) { a in
        let id = ClipID.stretch
        return Clip.stretchClip(id: id, duration: 2.8, a)
    }
}
