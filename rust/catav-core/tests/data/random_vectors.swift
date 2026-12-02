struct SplitMix64: RandomNumberGenerator {   // copied from CatKit/Behavior/ActivityPicker.swift
    var state: UInt64
    init(seed: UInt64) { state = seed }
    mutating func next() -> UInt64 {
        state &+= 0x9E37_79B9_7F4A_7C15
        var z = state
        z = (z ^ (z >> 30)) &* 0xBF58_476D_1CE4_E5B9
        z = (z ^ (z >> 27)) &* 0x94D0_49BB_1331_11EB
        return z ^ (z >> 31)
    }
}
func hex(_ d: Double) -> String { "0x" + String(d.bitPattern, radix: 16) }
var g = SplitMix64(seed: 42)
print("next", (0..<4).map { _ in "0x" + String(g.next(), radix: 16) }.joined(separator: " "))
var c = SplitMix64(seed: 7)
for (lo, hi) in [(0.0, 1.0), (8.0, 25.0), (-0.4, 0.4), (0.0, 2 * Double.pi), (5.0, 5.0)] {
    print("closed", lo, hi, (0..<3).map { _ in hex(Double.random(in: lo...hi, using: &c)) }.joined(separator: " "))
}
var h = SplitMix64(seed: 9)
for (lo, hi) in [(0.0, 1.0), (0.0, 3.7)] {
    print("halfOpen", lo, hi, (0..<3).map { _ in hex(Double.random(in: lo..<hi, using: &h)) }.joined(separator: " "))
}
var b = SplitMix64(seed: 11)
print("bool", (0..<16).map { _ in Bool.random(using: &b) ? "1" : "0" }.joined())
func moduleDraw(seed: UInt64, _ name: String, draw: UInt64, _ r: ClosedRange<Double>) -> Double {
    var hash: UInt64 = 0xCBF2_9CE4_8422_2325   // copied from BrainFacts.random(seed:_:draw:in:)
    for byte in name.utf8 { hash = (hash ^ UInt64(byte)) &* 0x0000_0100_0000_01B3 }
    var rng = SplitMix64(seed: seed ^ hash &+ draw &* 0x9E37_79B9_7F4A_7C15)
    return Double.random(in: r, using: &rng)
}
for name in ["dozing", "routines", "popcorn"] {
    print("module", name, (0..<3).map { hex(moduleDraw(seed: 42, name, draw: UInt64($0), 0...1)) }.joined(separator: " "))
}
