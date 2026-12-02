import AppKit
import CatKit

/// `-CatavEnergyProbe <preset>`: shows the cat in a real floating panel (Large, bottom-left corner)
/// and prints the app's own CPU use, and WindowServer's, over 30 s after a 10 s warm-up, then quits.
/// Presets: `idle`, `idle-christmas`, `asleep`, `asleep-christmas` (Christmas forced on with
/// "Always"), `idle-newyear-waves` (garland in waves and the scarf, Dec 28), `idle-backlight`
/// (backlight full, Custom). Used for the README's energy figures (`make energy`); it reads and
/// writes no settings.
@MainActor
enum EnergyProbe {
    static let warmUp: TimeInterval = 10
    static let measure: TimeInterval = 30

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

        DispatchQueue.main.asyncAfter(deadline: .now() + warmUp) {
            let start = (cpu: ownCPU(), server: windowServerCPU(), wall: Date())
            DispatchQueue.main.asyncAfter(deadline: .now() + measure) {
                let wall = Date().timeIntervalSince(start.wall)
                let own = (ownCPU() - start.cpu) / wall * 100
                let server = windowServerCPU().map { now in start.server.map { (now - $0) / wall * 100 } } ?? nil
                print(String(format: "ENERGY %@ catav %.2f%% windowserver %@", preset, own,
                             server.map { String(format: "%.2f%%", $0) } ?? "n/a"))
                exit(0)
            }
        }
    }

    /// This process's user + system CPU time, in seconds.
    private static func ownCPU() -> Double {
        var u = rusage()
        getrusage(RUSAGE_SELF, &u)
        func s(_ t: timeval) -> Double { Double(t.tv_sec) + Double(t.tv_usec) / 1e6 }
        return s(u.ru_utime) + s(u.ru_stime)
    }

    /// WindowServer's total CPU time in seconds (from `ps`), if it can be read.
    private static func windowServerCPU() -> Double? {
        func run(_ path: String, _ args: [String]) -> String? {
            let p = Process()
            p.executableURL = URL(fileURLWithPath: path)
            p.arguments = args
            let out = Pipe()
            p.standardOutput = out
            guard (try? p.run()) != nil else { return nil }
            p.waitUntilExit()
            return String(data: out.fileHandleForReading.readDataToEndOfFile(), encoding: .utf8)?
                .trimmingCharacters(in: .whitespacesAndNewlines)
        }
        guard let pid = run("/usr/bin/pgrep", ["-x", "WindowServer"])?.split(separator: "\n").first,
              let time = run("/bin/ps", ["-o", "time=", "-p", String(pid)]) else { return nil }
        // [[hh:]mm:]ss.ss
        return time.split(separator: ":").reduce(0.0) { $0 * 60 + (Double($1) ?? 0) }
    }
}
