import AppKit

/// A borderless, non-activating, click-through panel that floats above every app and Space.
final class CatPanel: NSPanel {
    init(contentRect: NSRect) {
        super.init(contentRect: contentRect, styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
        isOpaque = false
        backgroundColor = .clear
        hasShadow = false
        level = .statusBar
        collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .stationary, .ignoresCycle]
        ignoresMouseEvents = true
        isMovable = false
        hidesOnDeactivate = false
        isReleasedWhenClosed = false
        animationBehavior = .none
        setAccessibilityElement(false)
        setAccessibilityRole(.unknown)
    }

    override var canBecomeKey: Bool { false }
    override var canBecomeMain: Bool { false }
}
