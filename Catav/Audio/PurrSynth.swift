import AVFoundation

/// A soft, synthesized purr: brown noise pulsing at ~25 Hz with gentle fades.
/// The audio engine only runs while purring.
@MainActor
final class PurrSynth {
    private final class State: @unchecked Sendable {
        var gain: Float = 0
        var target: Float = 0
        var volume: Float = 0.5
        var phase: Double = 0
        var brown: Float = 0
        var lowpass: Float = 0
        var seed: UInt32 = 0x9E37_79B9
    }

    private let engine = AVAudioEngine()
    private let state = State()
    private var node: AVAudioSourceNode?
    private var stopWork: DispatchWorkItem?

    var volume: Float {
        get { state.volume }
        set { state.volume = max(0, min(newValue, 1)) }
    }

    func start() {
        stopWork?.cancel()
        state.target = 1
        guard !engine.isRunning else { return }
        if node == nil { attach() }
        try? engine.start()
    }

    func stop() {
        state.target = 0
        let work = DispatchWorkItem { [weak self] in
            MainActor.assumeIsolated {
                guard let self, self.state.target == 0 else { return }
                self.engine.pause()
            }
        }
        stopWork = work
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.8, execute: work)
    }

    private func attach() {
        let format = engine.outputNode.inputFormat(forBus: 0)
        let sampleRate = format.sampleRate > 0 ? format.sampleRate : 44_100
        let s = state
        let mono = AVAudioFormat(standardFormatWithSampleRate: sampleRate, channels: 1)!
        let src = AVAudioSourceNode(format: mono) { _, _, frameCount, bufferList -> OSStatus in
            let abl = UnsafeMutableAudioBufferListPointer(bufferList)
            let attack = Float(1 / (0.3 * sampleRate)), release = Float(1 / (0.6 * sampleRate))
            for frame in 0..<Int(frameCount) {
                s.gain += s.gain < s.target ? min(attack, s.target - s.gain) : -min(release, s.gain - s.target)
                s.seed = s.seed &* 1_664_525 &+ 1_013_904_223
                let white = Float(Int32(bitPattern: s.seed)) / Float(Int32.max)
                s.brown = (s.brown + 0.02 * white) / 1.02
                s.lowpass += 0.08 * (s.brown - s.lowpass)
                s.phase += 25.0 / sampleRate
                if s.phase >= 1 { s.phase -= 1 }
                let pulse = Float(0.55 + 0.45 * sin(2 * Double.pi * s.phase))
                let sample = s.lowpass * pulse * pulse * 3.2 * s.gain * s.volume
                for buffer in abl {
                    buffer.mData?.assumingMemoryBound(to: Float.self)[frame] = sample
                }
            }
            return noErr
        }
        engine.attach(src)
        engine.connect(src, to: engine.mainMixerNode, format: mono)
        node = src
    }
}
