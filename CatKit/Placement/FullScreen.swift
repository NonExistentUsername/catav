import CoreGraphics

public enum FullScreen {
    /// True when one of the app's windows covers the whole screen (within 1 pt).
    /// Both rectangles must be in the same coordinate space.
    public static func isFullScreen(appWindowBounds: [CGRect], screenFrame: CGRect) -> Bool {
        appWindowBounds.contains { w in
            abs(w.width - screenFrame.width) <= 1 && abs(w.height - screenFrame.height) <= 1
                && abs(w.minX - screenFrame.minX) <= 1 && abs(w.minY - screenFrame.minY) <= 1
        }
    }
}
