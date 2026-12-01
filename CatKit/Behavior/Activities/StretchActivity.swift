import CoreGraphics
import Foundation

public extension Activity {
    /// A full front stretch, paws reaching toward the viewer.
    static let stretch = Activity(name: "stretch", weight: 1, sleepyWeight: 1,
                                  clip: ClipSpec("stretch") { a in
        return Clip.stretchClip(duration: 2.8, a)
    })
}
