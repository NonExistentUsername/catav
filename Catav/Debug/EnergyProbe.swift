import AppKit
@_spi(Probe) import MacShell

/// `-CatavEnergyProbe <preset>`: shows the cat in a real floating panel (Large, bottom-left corner)
/// and prints the app's own CPU use, and WindowServer's, over 30 s after a 10 s warm-up, then quits
/// (`EnergyMeter`).
/// Presets: `idle`, `idle-christmas`, `asleep`, `asleep-christmas` (Christmas forced on with
/// "Always"), `idle-newyear-waves` (garland in waves and the scarf, Dec 28), `idle-backlight`
/// (backlight full, Custom), and `typing` (demo typing at a steady 8 keys/s, pop-ups on, for the
/// whole run). Used for the README's energy figures (`make energy`); it reads and writes no
/// settings.
@MainActor
enum EnergyProbe {
    /// `typing`'s text: only characters with a demo key, so every one is a key press. At 8 keys/s
    /// one pass (396 keys, from 0.8 s) outlasts the warm-up and the measurement (40 s), so the run
    /// never reaches the 2.2 s pause between passes.
    static let typingText = String(repeating: "the quick brown fox jumps over the lazy dog ", count: 9)
    /// `typing`'s pace: a key every 1/8 s (demo typing's own is 0.13–0.24 s, about 5.4 keys/s).
    static let typingInterval: TimeInterval = 1.0 / 8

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
        if preset == "typing" {
            view.demoKeyInterval = typingInterval...typingInterval
            view.demoText = typingText
        }

        EnergyMeter.start(preset: preset)
    }
}
