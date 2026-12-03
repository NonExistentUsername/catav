import AppKit
import MacShell

/// `-CatavEnergyProbe <preset> -CatavBackend rust`: `EnergyProbe`'s presets on the Rust core's
/// `CatView` (Core Animation fed by the core's layer ops), in the same floating panel at the Large
/// size, measured the same way (`EnergyMeter`). Each preset's options are set by their settings
/// keys, as the core stores them: module switches by module id, options by "module.name". It
/// reads and writes no settings. `make energy BACKEND=rust`.
@MainActor
enum RustEnergyProbe {
    static func run(preset: String) {
        var config = BrainConfig()
        config.modules.values["christmas.when"] = .number(2)
        config.modules.values["christmas"] = .bool(preset.hasSuffix("christmas"))
        if preset.hasPrefix("asleep") { config.sleepDelay = 3 }
        config.modules.values["newYear"] = .bool(preset.hasSuffix("newyear-waves"))
        config.modules.values["newYear.when"] = .number(2)
        config.modules.values["newYear.lightMode"] = .number(5)
        config.modules.values["keyboardBacklight.mode"] = .number(preset.hasSuffix("backlight") ? 2 : 1)
        config.modules.values["keyboardBacklight.brightness"] = .number(1)

        let size = CatSize.large.canvasSize
        let screen = NSScreen.main?.visibleFrame ?? CGRect(x: 0, y: 0, width: 1440, height: 900)
        let panel = CatPanel(contentRect: CGRect(x: screen.minX + 24, y: screen.minY + 24, width: size.width, height: size.height))
        let view = CatView(geometry: .make(.ansi), theme: .ink, config: config)
        // A config the core refused would measure the default cat instead.
        guard view.config == config else {
            print("ENERGY \(preset) refused: the core didn't take the preset's settings")
            exit(1)
        }
        view.tracksPointer = false
        view.frame = CGRect(origin: .zero, size: size)
        panel.contentView = view
        panel.orderFrontRegardless()
        view.receive(LocalTime(month: 12, day: 28, secondsIntoDay: 43200, southern: false))

        EnergyMeter.start(preset: preset)
    }
}
