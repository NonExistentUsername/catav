import AppKit
import CatKit

/// `-CatavEnergyProbe <preset>`: shows the cat in a real floating panel (Large, bottom-left corner)
/// and prints the app's own CPU use, and WindowServer's, over 30 s after a 10 s warm-up, then quits
/// (`EnergyMeter`).
/// Presets: `idle`, `idle-christmas`, `asleep`, `asleep-christmas` (Christmas forced on with
/// "Always"), `idle-newyear-waves` (garland in waves and the scarf, Dec 28), `idle-backlight`
/// (backlight full, Custom). Used for the README's energy figures (`make energy`); it reads and
/// writes no settings. `RustEnergyProbe` runs the same presets on the Rust core.
@MainActor
enum EnergyProbe {
    static func run(preset: String) {
        var config = BrainConfig()
        config.modules[ChristmasModule.when] = 2
        config.modules.set(.christmas, on: preset.hasSuffix("christmas"))
        if preset.hasPrefix("asleep") { config.sleepDelay = 3 }
        config.modules.set(.newYear, on: preset.hasSuffix("newyear-waves"))
        config.modules[NewYearModule.when] = 2
        config.modules[NewYearModule.lightMode] = 5
        config.modules[KeyboardBacklightModule.mode] = preset.hasSuffix("backlight") ? 2 : 1
        config.modules[KeyboardBacklightModule.brightness] = 1

        let size = CatSize.large.canvasSize
        let screen = NSScreen.main?.visibleFrame ?? CGRect(x: 0, y: 0, width: 1440, height: 900)
        let panel = CatPanel(contentRect: CGRect(x: screen.minX + 24, y: screen.minY + 24, width: size.width, height: size.height))
        let view = CatView(geometry: .make(.ansi), theme: .ink, config: config, clock: .live)
        view.tracksPointer = false
        view.frame = CGRect(origin: .zero, size: size)
        panel.contentView = view
        panel.orderFrontRegardless()
        view.receive(LocalTime(month: 12, day: 28, secondsIntoDay: 43200, southern: false))

        EnergyMeter.start(preset: preset)
    }
}
