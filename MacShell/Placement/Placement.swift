import CoreGraphics

// Mirrors of CatKit's `ScreenCorner`, `CornerAnchor`, `Placement` and `FullScreen`
// (CatKit/Placement/Placement.swift and FullScreen.swift), by the same names, for the Mac app on the
// Rust core. The anchor is stored as 1.0.0 stored it (`catav.anchor`, its `Codable` form); the
// arithmetic is the core's (`catav_core::placement`, through `CoreQuery`). The core refuses only
// numbers no screen has (not finite, or beyond ±1e9 points); each function says what it returns
// then.

public enum ScreenCorner: String, Codable, Sendable, CaseIterable {
    case topLeft, topRight, bottomLeft, bottomRight
}

/// Where the cat lives, stored relative to the nearest corner of a display's visible frame
/// (AppKit coordinates, y up) so it survives resolution, Dock and display changes.
public struct CornerAnchor: Codable, Sendable, Equatable {
    public var displayID: UInt32
    public var corner: ScreenCorner
    /// Inward distance from the corner to the window's matching corner.
    public var offset: CGVector

    public init(displayID: UInt32, corner: ScreenCorner, offset: CGVector) {
        self.displayID = displayID
        self.corner = corner
        self.offset = offset
    }
}

public enum Placement {
    /// Refused: the bottom-right corner itself.
    public static func anchor(for frame: CGRect, on visible: CGRect, displayID: UInt32) -> CornerAnchor {
        CoreQuery.anchor(for: frame, on: visible, displayID: displayID)
            ?? CornerAnchor(displayID: displayID, corner: .bottomRight, offset: .zero)
    }

    /// Refused: at the origin, as with no display.
    public static func frame(for anchor: CornerAnchor, size: CGSize, visibleFrames: [UInt32: CGRect], mainID: UInt32) -> CGRect {
        CoreQuery.frame(for: anchor, size: size, visibleFrames: visibleFrames, mainID: mainID)
            ?? CGRect(origin: .zero, size: size)
    }

    /// Moves `rect` the least amount needed to sit fully inside `bounds`. Refused: `rect`.
    public static func clamp(_ rect: CGRect, into bounds: CGRect) -> CGRect {
        CoreQuery.clamp(rect, into: bounds) ?? rect
    }

    /// Where the cat should be: its saved anchor, else the default corner of the preferred display
    /// (falling back to the main one). `nil` when no displays are attached, or refused.
    public static func targetFrame(anchor: CornerAnchor?, size: CGSize, visibleFrames: [UInt32: CGRect],
                                   mainID: UInt32?, preferredID: UInt32?) -> CGRect? {
        CoreQuery.targetFrame(anchor: anchor, size: size, visibleFrames: visibleFrames, mainID: mainID, preferredID: preferredID)
            ?? nil
    }

    /// Bottom-right of the main display's visible frame (above the Dock), with a 16 pt margin.
    /// Refused: at the origin.
    public static func defaultFrame(size: CGSize, mainVisible: CGRect) -> CGRect {
        CoreQuery.defaultFrame(size: size, mainVisible: mainVisible) ?? CGRect(origin: .zero, size: size)
    }
}

public enum FullScreen {
    /// True when one of the app's windows covers the whole screen (within 1 pt).
    /// Both rectangles must be in the same coordinate space. Refused: false.
    public static func isFullScreen(appWindowBounds: [CGRect], screenFrame: CGRect) -> Bool {
        CoreQuery.isFullScreen(appWindowBounds: appWindowBounds, screenFrame: screenFrame) ?? false
    }
}
