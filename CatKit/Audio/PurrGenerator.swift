import AVFoundation
import Synchronization

/// A soft synthesized purr: brown noise pulsing at ~25 Hz with gentle fades.
///
/// Thread-safety: `volume` and play state are atomics written from the main thread and read on
/// the real-time audio thread. All other synthesis state lives in the render closure and is only
/// touched by the audio thread. The render closure is built in a nonisolated context and marked
/// `@Sendable`, so Swift never inserts a main-actor check into it.
public final class PurrGenerator: Sendable {
    private let targetBits = Atomic<UInt32>(Float(0).bitPattern)
    private let volumeBits = Atomic<UInt32>(Float(0.5).bitPattern)

    public init() {}

    public var volume: Float {
        get { Float(bitPattern: volumeBits.load(ordering: .relaxed)) }
        set { volumeBits.store(max(0, min(newValue, 1)).bitPattern, ordering: .relaxed) }
    }

    public var isPlaying: Bool { Float(bitPattern: targetBits.load(ordering: .relaxed)) > 0 }

    public func setPlaying(_ on: Bool) {
        targetBits.store(Float(on ? 1 : 0).bitPattern, ordering: .relaxed)
    }

    fileprivate var target: Float { Float(bitPattern: targetBits.load(ordering: .relaxed)) }

    /// Synthesis state owned by the audio thread.
    private final class Voice: @unchecked Sendable {
        var gain: Float = 0
        var phase: Double = 0
        var brown: Float = 0
        var lowpass: Float = 0
        var seed: UInt32 = 0x9E37_79B9
    }

    public nonisolated static func makeNode(generator: PurrGenerator, sampleRate: Double) -> AVAudioSourceNode {
        let voice = Voice()
        let format = AVAudioFormat(standardFormatWithSampleRate: sampleRate, channels: 1)!
        let attack = Float(1 / (0.3 * sampleRate)), release = Float(1 / (0.6 * sampleRate))
        return AVAudioSourceNode(format: format) { @Sendable _, _, frameCount, bufferList -> OSStatus in
            let abl = UnsafeMutableAudioBufferListPointer(bufferList)
            let target = generator.target, volume = generator.volume
            let v = voice
            for frame in 0..<Int(frameCount) {
                v.gain += v.gain < target ? min(attack, target - v.gain) : -min(release, v.gain - target)
                v.seed = v.seed &* 1_664_525 &+ 1_013_904_223
                let white = Float(Int32(bitPattern: v.seed)) / Float(Int32.max)
                v.brown = (v.brown + 0.02 * white) / 1.02
                v.lowpass += 0.08 * (v.brown - v.lowpass)
                v.phase += 25.0 / sampleRate
                if v.phase >= 1 { v.phase -= 1 }
                let pulse = Float(0.55 + 0.45 * sin(2 * Double.pi * v.phase))
                let sample = v.lowpass * pulse * pulse * 3.2 * v.gain * volume
                for buffer in abl {
                    buffer.mData?.assumingMemoryBound(to: Float.self)[frame] = sample
                }
            }
            return noErr
        }
    }
}
