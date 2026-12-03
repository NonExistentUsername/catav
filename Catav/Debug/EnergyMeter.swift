import Foundation

/// The energy probes' measurement (`make energy`), the same for both backends (`EnergyProbe` on
/// CatKit, `RustEnergyProbe` on the Rust core): after a 10 s warm-up it measures the app's own CPU
/// use, and WindowServer's, over 30 s, prints `ENERGY <preset> catav X% windowserver Y%` (% of one
/// core) and quits.
@MainActor
enum EnergyMeter {
    static let warmUp: TimeInterval = 10
    static let measure: TimeInterval = 30

    /// Measures the cat already on screen.
    static func start(preset: String) {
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
