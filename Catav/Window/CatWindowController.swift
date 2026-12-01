import AppKit
import CatKit

/// Owns the floating cat: placement per display, ⌥-drag, hide/show, sizes, full-screen hiding.
@MainActor
final class CatWindowController {
    let panel: CatPanel
    let catView: CatView
    private let host: CatHostView
    private unowned let model: AppModel
    private var hoverTimer: Timer?
    private var fullScreenTimer: Timer?
    private var autoHidden = false
    private var visibilityGeneration = 0
    private var observers: [NSObjectProtocol] = []

    init(model: AppModel) {
        self.model = model
        let s = model.settings
        catView = CatView(geometry: model.layout.geometry, theme: AppArt.resolve(s.theme), config: s.brainConfig, clock: .live,
                          art: AppArt.library)
        catView.labels = model.layout.labels
        catView.showPopups = s.showKeyPopups
        let size = s.size.canvasSize
        panel = CatPanel(contentRect: CGRect(origin: .zero, size: size))
        host = CatHostView(frame: CGRect(origin: .zero, size: size))
        host.autoresizingMask = [.width, .height]
        catView.frame = host.bounds
        catView.autoresizingMask = [.width, .height]
        host.addSubview(catView)
        panel.contentView = host
        host.onDragBegan = { [weak self] in self?.catView.dragBegan() }
        host.onDragEnded = { [weak self] in self?.dragEnded() }
        applySettings()
        restorePosition()
        observe()
        hoverTimer = Timer.scheduledTimer(withTimeInterval: 1.0 / 10, repeats: true) { [weak self] _ in
            MainActor.assumeIsolated { self?.updateHover() }
        }
    }

    // MARK: Visibility

    func show(animated: Bool) {
        visibilityGeneration += 1
        guard !panel.isVisible || panel.alphaValue < 1 else { return }
        guard let target = currentTargetFrame() else { return }
        catView.isPaused = false
        if animated {
            panel.setFrame(target.offsetBy(dx: 0, dy: -12), display: false)
            panel.alphaValue = 0
            panel.orderFrontRegardless()
            NSAnimationContext.runAnimationGroup { ctx in
                ctx.duration = 0.28
                ctx.timingFunction = CAMediaTimingFunction(controlPoints: 0.2, 0.9, 0.3, 1)
                panel.animator().setFrame(target, display: true)
                panel.animator().alphaValue = 1
            }
        } else {
            panel.setFrame(target, display: true)
            panel.alphaValue = 1
            panel.orderFrontRegardless()
        }
    }

    func hide(animated: Bool) {
        visibilityGeneration += 1
        let generation = visibilityGeneration
        guard panel.isVisible else { return }
        if animated {
            let frame = panel.frame
            NSAnimationContext.runAnimationGroup({ ctx in
                ctx.duration = 0.22
                ctx.timingFunction = CAMediaTimingFunction(name: .easeIn)
                panel.animator().setFrame(frame.offsetBy(dx: 0, dy: -12), display: true)
                panel.animator().alphaValue = 0
            }, completionHandler: {
                MainActor.assumeIsolated {
                    // A show() that started meanwhile wins.
                    guard self.visibilityGeneration == generation else { return }
                    self.panel.orderOut(nil)
                    self.panel.setFrame(frame, display: false)
                    self.catView.isPaused = true
                }
            })
        } else {
            panel.orderOut(nil)
            catView.isPaused = true
        }
    }

    func toggle() {
        model.settings.catVisible.toggle()
        model.settings.catVisible ? show(animated: true) : hide(animated: true)
    }

    // MARK: Settings

    func applySettings() {
        let s = model.settings
        let theme = AppArt.resolve(s.theme)
        if catView.theme.fur != theme.fur || catView.theme.eyes != theme.eyes || catView.theme.accessory != theme.accessory
            || catView.theme.keyboard != theme.keyboard {
            var t = theme
            t.increaseContrast = catView.theme.increaseContrast
            catView.theme = t
        }
        catView.config = s.brainConfig
        catView.showPopups = s.showKeyPopups
        panel.sharingType = s.hideFromCapture ? .none : .readOnly
        if abs(panel.frame.width - s.size.canvasSize.width) > 0.5 { applySize() }
    }

    func applySize() {
        let size = model.settings.size.canvasSize
        let old = panel.frame
        // Keep the corner the cat is anchored to fixed while resizing.
        var frame = CGRect(origin: old.origin, size: size)
        if let screen = panel.screen ?? NSScreen.screens.first {
            let a = Placement.anchor(for: old, on: screen.visibleFrame, displayID: screen.displayID)
            frame = Placement.frame(for: a, size: size, visibleFrames: Self.visibleFrames(), mainID: Self.primaryDisplayID ?? screen.displayID)
        }
        panel.setFrame(frame, display: true)
    }

    func moveToDisplay(_ id: UInt32?) {
        model.settings.displayID = id
        model.settings.anchor = nil
        restorePosition()
    }

    // MARK: Placement

    /// `nil` while no displays are attached (e.g. a desktop Mac with its monitor unplugged).
    private func currentTargetFrame() -> CGRect? {
        Placement.targetFrame(anchor: model.settings.anchor, size: model.settings.size.canvasSize,
                              visibleFrames: Self.visibleFrames(), mainID: Self.primaryDisplayID,
                              preferredID: model.settings.displayID)
    }

    func restorePosition() {
        guard let frame = currentTargetFrame() else { return }
        panel.setFrame(frame, display: true)
    }

    /// The display with the menu bar (not `NSScreen.main`, which follows the key window).
    static var primaryDisplayID: UInt32? { NSScreen.screens.first?.displayID }

    private func dragEnded() {
        let frame = panel.frame
        guard let screen = NSScreen.screens.first(where: { $0.frame.contains(CGPoint(x: frame.midX, y: frame.midY)) })
            ?? panel.screen ?? NSScreen.screens.first else { return }
        let clamped = Placement.clamp(frame, into: screen.visibleFrame)
        if clamped != frame {
            NSAnimationContext.runAnimationGroup { ctx in
                ctx.duration = 0.2
                panel.animator().setFrame(clamped, display: true)
            }
        }
        model.settings.displayID = screen.displayID
        model.settings.anchor = Placement.anchor(for: clamped, on: screen.visibleFrame, displayID: screen.displayID)
        catView.dragEnded()
    }

    static func visibleFrames() -> [UInt32: CGRect] {
        Dictionary(NSScreen.screens.map { ($0.displayID, $0.visibleFrame) }, uniquingKeysWith: { a, _ in a })
    }

    // MARK: Hover (⌥ to move)

    private func updateHover() {
        guard panel.isVisible else { return }
        let inside = panel.frame.insetBy(dx: 8, dy: 6).contains(NSEvent.mouseLocation)
        let option = NSEvent.modifierFlags.contains(.option)
        let grabbable = (inside && option) || host.isDragging
        if panel.ignoresMouseEvents == grabbable {
            panel.ignoresMouseEvents = !grabbable
            catView.setGrabbable(grabbable)
            if grabbable { NSCursor.openHand.set() } else if !host.isDragging { NSCursor.arrow.set() }
        }
    }

    // MARK: Observers

    private func observe() {
        let nc = NotificationCenter.default, ws = NSWorkspace.shared.notificationCenter
        observers.append(nc.addObserver(forName: NSApplication.didChangeScreenParametersNotification, object: nil, queue: .main) { [weak self] _ in
            MainActor.assumeIsolated { self?.restorePosition() }
        })
        observers.append(ws.addObserver(forName: NSWorkspace.screensDidSleepNotification, object: nil, queue: .main) { [weak self] _ in
            MainActor.assumeIsolated { self?.catView.isPaused = true }
        })
        observers.append(ws.addObserver(forName: NSWorkspace.screensDidWakeNotification, object: nil, queue: .main) { [weak self] _ in
            MainActor.assumeIsolated { self?.resumeIfVisible() }
        })
        observers.append(ws.addObserver(forName: NSWorkspace.sessionDidResignActiveNotification, object: nil, queue: .main) { [weak self] _ in
            MainActor.assumeIsolated { self?.catView.isPaused = true }
        })
        observers.append(ws.addObserver(forName: NSWorkspace.sessionDidBecomeActiveNotification, object: nil, queue: .main) { [weak self] _ in
            MainActor.assumeIsolated { self?.resumeIfVisible() }
        })
        observers.append(nc.addObserver(forName: NSWindow.didChangeOcclusionStateNotification, object: panel, queue: .main) { [weak self] _ in
            MainActor.assumeIsolated {
                guard let self else { return }
                self.catView.isPaused = !self.panel.occlusionState.contains(.visible)
            }
        })
        fullScreenTimer = Timer.scheduledTimer(withTimeInterval: 1, repeats: true) { [weak self] _ in
            MainActor.assumeIsolated { self?.checkFullScreen() }
        }
    }

    private func resumeIfVisible() {
        catView.isPaused = !(panel.isVisible && panel.occlusionState.contains(.visible))
    }

    private func checkFullScreen() {
        guard model.settings.catVisible else { return }
        guard model.settings.hideInFullScreen else {
            if autoHidden { autoHidden = false; show(animated: true) }
            return
        }
        let fullScreen = frontAppIsFullScreen()
        if fullScreen, panel.isVisible, !autoHidden {
            autoHidden = true
            hide(animated: true)
        } else if !fullScreen, autoHidden {
            autoHidden = false
            show(animated: true)
        }
    }

    private func frontAppIsFullScreen() -> Bool {
        guard let pid = NSWorkspace.shared.frontmostApplication?.processIdentifier,
              let screen = panel.screen ?? NSScreen.screens.first,
              let info = CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID) as? [[String: Any]]
        else { return false }
        let bounds: [CGRect] = info.compactMap { w in
            guard (w[kCGWindowOwnerPID as String] as? Int32) == pid, (w[kCGWindowLayer as String] as? Int) == 0,
                  let dict = w[kCGWindowBounds as String] as? NSDictionary,
                  let rect = CGRect(dictionaryRepresentation: dict as CFDictionary) else { return nil }
            return rect
        }
        // CG window bounds are top-left based on the primary display.
        let primaryHeight = NSScreen.screens.first?.frame.height ?? screen.frame.height
        let f = screen.frame
        let cgScreen = CGRect(x: f.minX, y: primaryHeight - f.maxY, width: f.width, height: f.height)
        return FullScreen.isFullScreen(appWindowBounds: bounds, screenFrame: cgScreen)
    }
}

/// Hosts the cat and handles ⌥-drag (only receives mouse events while ⌥ is held over the cat).
final class CatHostView: NSView {
    var onDragBegan: (() -> Void)?
    var onDragEnded: (() -> Void)?
    private(set) var isDragging = false
    private var grabOffset: CGPoint = .zero

    override func hitTest(_ point: NSPoint) -> NSView? { frame.contains(point) ? self : nil }
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }

    override func mouseDown(with event: NSEvent) {
        guard let window else { return }
        isDragging = true
        let mouse = NSEvent.mouseLocation
        grabOffset = CGPoint(x: mouse.x - window.frame.minX, y: mouse.y - window.frame.minY)
        NSCursor.closedHand.set()
        onDragBegan?()
    }

    override func mouseDragged(with event: NSEvent) {
        guard isDragging, let window else { return }
        let mouse = NSEvent.mouseLocation
        window.setFrameOrigin(CGPoint(x: mouse.x - grabOffset.x, y: mouse.y - grabOffset.y))
    }

    override func mouseUp(with event: NSEvent) {
        guard isDragging else { return }
        isDragging = false
        NSCursor.openHand.set()
        onDragEnded?()
    }
}

extension NSScreen {
    var displayID: UInt32 {
        (deviceDescription[NSDeviceDescriptionKey("NSScreenNumber")] as? NSNumber)?.uint32Value ?? 0
    }
}
