import AppKit

@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate {
    let model = AppModel()

    func applicationDidFinishLaunching(_ notification: Notification) {
        if let dir = UserDefaults.standard.string(forKey: "CatavSnapshotUI") {
            UISnapshot.run(model: model, directory: dir)
            return
        }
        if UserDefaults.standard.bool(forKey: "CatavBacklightProbe") {
            // Prints this Mac's keyboard backlight level five times, a second apart, and quits.
            let reader = KeyboardBacklightReader()
            for _ in 0..<5 {
                print("BACKLIGHT", reader.level().map { String(format: "%.3f", $0) } ?? "none")
                Thread.sleep(forTimeInterval: 1)
            }
            exit(0)
        }
        if let preset = UserDefaults.standard.string(forKey: "CatavEnergyProbe") {
            EnergyProbe.run(preset: preset)
            return
        }
        model.start()
    }

    func applicationWillTerminate(_ notification: Notification) {
        model.stop()
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { false }
}
