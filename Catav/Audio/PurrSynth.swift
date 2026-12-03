import AVFoundation
import MacShell

/// Plays `PurrGenerator`. The audio engine only runs while purring (plus its fade-out).
@MainActor
final class PurrSynth {
    private let engine = AVAudioEngine()
    private let generator = PurrGenerator()
    private var attached = false
    private var stopWork: DispatchWorkItem?

    var volume: Float {
        get { generator.volume }
        set { generator.volume = newValue }
    }

    func start() {
        stopWork?.cancel()
        generator.setPlaying(true)
        guard !engine.isRunning else { return }
        if !attached {
            let rate = engine.outputNode.inputFormat(forBus: 0).sampleRate
            let node = PurrGenerator.makeNode(generator: generator, sampleRate: rate > 0 ? rate : 44_100)
            engine.attach(node)
            engine.connect(node, to: engine.mainMixerNode, format: node.outputFormat(forBus: 0))
            attached = true
        }
        try? engine.start()
    }

    func stop() {
        generator.setPlaying(false)
        let work = DispatchWorkItem { [weak self] in
            MainActor.assumeIsolated {
                guard let self, !self.generator.isPlaying else { return }
                self.engine.pause()
            }
        }
        stopWork = work
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.8, execute: work)
    }
}
