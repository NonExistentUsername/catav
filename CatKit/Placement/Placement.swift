import CoreGraphics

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
    public static let margin: CGFloat = 16

    public static func anchor(for frame: CGRect, on visible: CGRect, displayID: UInt32) -> CornerAnchor {
        let left = frame.midX < visible.midX
        let bottom = frame.midY < visible.midY
        let corner: ScreenCorner = bottom ? (left ? .bottomLeft : .bottomRight) : (left ? .topLeft : .topRight)
        let dx = left ? frame.minX - visible.minX : visible.maxX - frame.maxX
        let dy = bottom ? frame.minY - visible.minY : visible.maxY - frame.maxY
        return CornerAnchor(displayID: displayID, corner: corner, offset: CGVector(dx: dx, dy: dy))
    }

    public static func frame(for anchor: CornerAnchor, size: CGSize, visibleFrames: [UInt32: CGRect], mainID: UInt32) -> CGRect {
        guard let visible = visibleFrames[anchor.displayID] ?? visibleFrames[mainID] ?? visibleFrames.values.first else {
            return CGRect(origin: .zero, size: size)
        }
        let x: CGFloat, y: CGFloat
        switch anchor.corner {
        case .bottomLeft: x = visible.minX + anchor.offset.dx; y = visible.minY + anchor.offset.dy
        case .bottomRight: x = visible.maxX - anchor.offset.dx - size.width; y = visible.minY + anchor.offset.dy
        case .topLeft: x = visible.minX + anchor.offset.dx; y = visible.maxY - anchor.offset.dy - size.height
        case .topRight: x = visible.maxX - anchor.offset.dx - size.width; y = visible.maxY - anchor.offset.dy - size.height
        }
        return clamp(CGRect(origin: CGPoint(x: x, y: y), size: size), into: visible)
    }

    /// Moves `rect` the least amount needed to sit fully inside `bounds`.
    public static func clamp(_ rect: CGRect, into bounds: CGRect) -> CGRect {
        var r = rect
        if r.width > bounds.width { r.origin.x = bounds.minX } else {
            r.origin.x = min(max(r.minX, bounds.minX), bounds.maxX - r.width)
        }
        if r.height > bounds.height { r.origin.y = bounds.minY } else {
            r.origin.y = min(max(r.minY, bounds.minY), bounds.maxY - r.height)
        }
        return r
    }

    /// Where the cat should be: its saved anchor, else the default corner of the preferred display
    /// (falling back to the main one). `nil` when no displays are attached.
    public static func targetFrame(anchor: CornerAnchor?, size: CGSize, visibleFrames: [UInt32: CGRect],
                                   mainID: UInt32?, preferredID: UInt32?) -> CGRect? {
        guard !visibleFrames.isEmpty else { return nil }
        let main = mainID.flatMap { visibleFrames[$0] != nil ? $0 : nil } ?? visibleFrames.keys.sorted()[0]
        if let anchor { return frame(for: anchor, size: size, visibleFrames: visibleFrames, mainID: main) }
        let visible = preferredID.flatMap { visibleFrames[$0] } ?? visibleFrames[main]!
        return defaultFrame(size: size, mainVisible: visible)
    }

    /// Bottom-right of the main display's visible frame (above the Dock), with a 16 pt margin.
    public static func defaultFrame(size: CGSize, mainVisible: CGRect) -> CGRect {
        CGRect(x: mainVisible.maxX - margin - size.width, y: mainVisible.minY + margin, width: size.width, height: size.height)
    }
}
