import CoreGraphics
import Foundation

/// One firework: when it bursts (seconds from midnight), where, how big, and its colors.
public struct Burst: Sendable, Equatable {
    public var time: Double
    public var center: CGPoint
    public var radius: CGFloat
    public var sparks: Int
    public var palette: Int
    /// In the sky to the cat's right (else left).
    public var right: Bool
    /// Seeds its sparks' spread.
    public var seed: UInt64
}

/// The fireworks of one evening, a pure function of its seed: now and then from 18:00, more often in
/// the last half minute, a finale of 12 bursts in the first 10 s of the year, then now and then
/// until 00:30. Bursts alternate sides of the cat, in the empty sky beside and above it.
public enum FireworksSchedule {
    /// A burst blooms, droops and fades over this long.
    public static let life: Double = 2.2
    /// Trail, head, tip colors: gold, teal, magenta, red, blue, green, silver.
    public static let palettes: [(trail: UInt32, head: UInt32, tip: UInt32)] = [
        (0xFFC23D, 0xFFF4CF, 0xFF5FA8), (0x3ED9C8, 0xE6FFFB, 0x8E7CFF), (0xFF4FB2, 0xFFE3F3, 0xFFD23F),
        (0xFF4A3D, 0xFFE0D6, 0xFFC94A), (0x5B8CFF, 0xE4ECFF, 0x7CF0FF), (0x4DE07A, 0xE8FFEE, 0xFFF07A),
        (0xDDE6F2, 0xFFFFFF, 0xA9C6FF),
    ]

    public static func night(seed: UInt64) -> [Burst] {
        var rng = SplitMix64(seed: seed &* 0x2545_F491_4F6C_DD1D &+ 2026)
        func r(_ range: ClosedRange<Double>) -> Double { Double.random(in: range, using: &rng) }
        var out: [Burst] = []
        var right = r(0...1) < 0.5
        func add(_ t: Double, big: Bool = false) {
            let center = right ? CGPoint(x: r(148...184), y: r(14...44)) : CGPoint(x: r(18...52), y: r(16...48))
            out.append(Burst(time: t, center: center, radius: CGFloat(big ? r(15...22) : r(12...21)),
                             sparks: Int(r(20...30)), palette: Int(r(0...6.999)), right: right,
                             seed: UInt64(r(1...1e9))))
            right.toggle()
        }
        var t = NewYearClock.eveningStart + r(10...40)
        while t < -30 { add(t); t += r(45...90) }
        t = -30 + r(0...4)
        while t < -1 { add(t); t += r(8...12) }
        for k in 0..<12 { add(Double(k) * 10 / 12 + r(0...0.4), big: true) }
        t = 12 + r(48...108)
        while t <= NewYearClock.eveningEnd { add(t); t += r(60...120) }
        return out.sorted { $0.time < $1.time }
    }

    /// Index of the first burst after `s` in a sorted night.
    static func firstAfter(_ s: Double, in night: [Burst]) -> Int {
        var lo = 0, hi = night.count
        while lo < hi {
            let mid = (lo + hi) / 2
            if night[mid].time <= s { lo = mid + 1 } else { hi = mid }
        }
        return lo
    }
}
