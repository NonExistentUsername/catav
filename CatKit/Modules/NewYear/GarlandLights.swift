import Foundation

/// The garland's bulbs: color sets as on real light strings, and the eight functions of a classic
/// light-string controller, each a brightness (0.15 … 1) per bulb from the time.
public enum GarlandLights {
    public struct Bulb: Sendable, Equatable {
        /// The glass, its hot core, and the light it throws.
        public var body: UInt32, core: UInt32, glow: UInt32
    }

    static let red = Bulb(body: 0xE0303A, core: 0xFFB8AE, glow: 0xFF3A3A)
    static let green = Bulb(body: 0x1FA246, core: 0xBDFFC9, glow: 0x3EE06C)
    static let blue = Bulb(body: 0x2A5FEA, core: 0xBCCDFF, glow: 0x4F80FF)
    static let amber = Bulb(body: 0xF0A012, core: 0xFFF0BA, glow: 0xFFB52E)
    static let pink = Bulb(body: 0xD52F95, core: 0xFFC6E8, glow: 0xFF52B8)

    /// By the Colors option: classic multicolor, warm white, cool white, red & green, blue & silver, gold.
    public static let sets: [[Bulb]] = [
        [red, green, blue, amber, pink],
        [Bulb(body: 0xFFD07E, core: 0xFFF7E2, glow: 0xFFC35A)],
        [Bulb(body: 0xDCEBFF, core: 0xFFFFFF, glow: 0xA9CCFF)],
        [red, green],
        [blue, Bulb(body: 0xE6EBF2, core: 0xFFFFFF, glow: 0xC9D6E8)],
        [Bulb(body: 0xF2B632, core: 0xFFF1C2, glow: 0xFFC245)],
    ]

    public static let dim = 0.15

    /// Bulb `bulb` of `count` at time `t` under `mode`:
    /// 0 Combination (each of the others for 30 s, in turn), 1 Steady, 2 Twinkle, 3 Slow fade,
    /// 4 Chase, 5 In waves, 6 Alternating flash, 7 Random sparkle.
    public static func brightness(mode: Int, bulb: Int, count: Int, t: TimeInterval) -> Double {
        switch mode {
        case 1:
            return 1
        case 2:   // each bulb dips briefly at its own moments
            let period = 2.6 + 1.8 * unit(bulb, 1), phase = period * unit(bulb, 2)
            let u = (t + phase).truncatingRemainder(dividingBy: period)
            return u < 0.35 ? 0.25 + 0.75 * abs(u / 0.175 - 1) : 1
        case 3:   // all breathe together over 4 s
            return dim + (1 - dim) * (0.5 + 0.5 * cos(2 * .pi * t / 4))
        case 4:   // one in three, stepping every 0.3 s
            let step = Int(floor(t / 0.3))
            return ((bulb - step) % 3 + 3) % 3 == 0 ? 1 : dim
        case 5:   // a soft wave runs along the string every 3 s
            let x = Double(bulb) / Double(max(count, 1))
            return dim + (1 - dim) * (0.5 + 0.5 * sin(2 * .pi * (t / 3 - x * 2)))
        case 6:   // odd and even swap every 0.6 s
            return bulb % 2 == Int(floor(t / 0.6)) % 2 ? 1 : dim
        case 7:   // about one in eight flashes bright for 0.12 s, the rest at a gentle glow
            return hash(bulb, Int(floor(t / 0.12))) % 8 == 0 ? 1 : 0.55
        default:  // Combination: the seven in turn, 30 s each
            let sub = 1 + Int(floor(t / 30)) % 7
            return brightness(mode: sub, bulb: bulb, count: count, t: t)
        }
    }

    /// A fixed pseudo-random number for a bulb and a salt.
    static func hash(_ a: Int, _ b: Int) -> UInt64 {
        var z = UInt64(bitPattern: Int64(a &* 0x9E37_79B9 &+ b &* 0x85EB_CA6B)) &+ 0x9E37_79B9_7F4A_7C15
        z = (z ^ (z >> 30)) &* 0xBF58_476D_1CE4_E5B9
        z = (z ^ (z >> 27)) &* 0x94D0_49BB_1331_11EB
        return z ^ (z >> 31)
    }

    static func unit(_ a: Int, _ b: Int) -> Double { Double(hash(a, b) % 10_000) / 10_000 }
}
