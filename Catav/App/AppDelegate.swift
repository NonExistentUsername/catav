import AppKit

@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate {
    let model = AppModel()

    func applicationDidFinishLaunching(_ notification: Notification) {
        if let dir = UserDefaults.standard.string(forKey: "CatavSnapshotUI") {
            UISnapshot.run(model: model, directory: dir)
            return
        }
        if UserDefaults.standard.string(forKey: "CatavLayerSnap") != nil {
            // `-CatavLayerSnap <ops-dir> <png-dir>`: draws catav-snap's op streams with the Core
            // Animation backend into PNGs and quits (`make ca-parity`).
            LayerSnapProbe.run(arguments: CommandLine.arguments)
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
