import AppKit

@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate {
    let model = AppModel()

    func applicationDidFinishLaunching(_ notification: Notification) {
        if let dir = UserDefaults.standard.string(forKey: "CatavSnapshotUI") {
            UISnapshot.run(model: model, directory: dir)
            return
        }
        if UserDefaults.standard.bool(forKey: "CatavAudioProbe") {
            // Prints the battery reading once, then which apps use audio and how they classify, five
            // times, 2 s apart, and quits.
            print("BATTERY \(BatterySensor().read())")
            let sensor = AudioActivitySensor()
            for _ in 0..<5 {
                let p = sensor.processes()
                print("AUDIO processes \(p.count), playing \(p.filter(\.output).map(\.bundleID)), recording \(p.filter(\.input).count) → \(sensor.read())")
                Thread.sleep(forTimeInterval: 2)
            }
            exit(0)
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
        if UserDefaults.standard.string(forKey: "CatavLayerSnap") != nil {
            // `-CatavLayerSnap <ops-dir> <png-dir>`: draws catav-snap's op streams with the Core
            // Animation backend into PNGs and quits (`make ca-parity`).
            LayerSnapProbe.run(arguments: CommandLine.arguments)
        }
        if let preset = UserDefaults.standard.string(forKey: "CatavEnergyProbe") {
            // `-CatavBackend rust`: the same presets on the Rust core's view.
            if UserDefaults.standard.string(forKey: "CatavBackend") == "rust" {
                RustEnergyProbe.run(preset: preset)
            } else {
                EnergyProbe.run(preset: preset)
            }
            return
        }
        model.start()
    }

    func applicationWillTerminate(_ notification: Notification) {
        model.stop()
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { false }
}
