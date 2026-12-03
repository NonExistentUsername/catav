import AppKit
import MacShell
import SwiftUI

/// `-CatavSnapshotUI <dir>`: renders the app's SwiftUI screens to PNGs (light and dark) and quits.
/// Used to review UI design without screen-recording permission.
@MainActor
enum UISnapshot {
    static func run(model: AppModel, directory: String) {
        let dir = URL(fileURLWithPath: directory, isDirectory: true)
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        model.applySnapshotSample()
        var screens: [(String, AnyView, CGSize?)] = [
            ("menu", AnyView(MenuBarView(model: model)), nil),
        ]
        screens += [
            ("settings-general", AnyView(GeneralSettings(model: model).frame(width: 560)), nil),
            ("settings-cat", AnyView(CatSettings(settings: model.settings).frame(width: 560)), nil),
            ("settings-behavior", AnyView(BehaviorSettings(settings: model.settings).frame(width: 560)), nil),
            // The whole scrolling form, every feature's section (the window shows about the first 600 points).
            ("settings-behavior-full", AnyView(BehaviorSettings(settings: model.settings, height: 2400).frame(width: 560)), CGSize(width: 560, height: 2400)),
            // A feature's preview stage open (Routines, the first section with options below it).
            ("settings-behavior-preview", AnyView(BehaviorSettings(settings: model.settings, height: 900, previewing: .routines).frame(width: 560)), CGSize(width: 560, height: 900)),
            ("settings-privacy", AnyView(PrivacySettings(model: model).frame(width: 560)), nil),
            ("settings-about", AnyView(AboutSettings().frame(width: 560)), nil),
        ]
        for i in 0..<4 {
            screens.append(("onboarding-\(i + 1)", AnyView(OnboardingView(model: model, finish: {}, step: i)), CGSize(width: 560, height: 500)))
        }
        screens += extraScreens(model)
        for (name, view, size) in screens {
            for (suffix, appearance) in [("light", NSAppearance.Name.aqua), ("dark", .darkAqua)] {
                render(view, size: size, appearance: appearance, to: dir.appendingPathComponent("\(name)-\(suffix).png"))
            }
        }
        print("UISnapshot: wrote \(screens.count * 2) images to \(dir.path)")
        exit(0)
    }

    /// Additional screens register here as they are built (settings, onboarding).
    static var extraScreens: (AppModel) -> [(String, AnyView, CGSize?)] = { _ in [] }

    static func render(_ view: AnyView, size: CGSize?, appearance: NSAppearance.Name, to url: URL) {
        let host = NSHostingView(rootView: AnyView(view.background(Color(nsColor: .windowBackgroundColor))))
        host.appearance = NSAppearance(named: appearance)
        let fitting = size ?? host.fittingSize
        let window = NSWindow(contentRect: CGRect(origin: .zero, size: fitting), styleMask: [.borderless],
                              backing: .buffered, defer: false)
        window.appearance = NSAppearance(named: appearance)
        window.backgroundColor = .windowBackgroundColor
        window.contentView = host
        host.frame = CGRect(origin: .zero, size: fitting)
        host.layoutSubtreeIfNeeded()
        RunLoop.current.run(until: Date().addingTimeInterval(0.4))
        host.layoutSubtreeIfNeeded()
        guard let rep = host.bitmapImageRepForCachingDisplay(in: host.bounds) else { return }
        host.cacheDisplay(in: host.bounds, to: rep)
        try? rep.representation(using: .png, properties: [:])?.write(to: url)
    }
}
