import AVFoundation
import Testing
import MacShell

@Suite struct PurrGeneratorTests {
    // C1: the purr render block must run on the real-time audio thread without trapping.
    @MainActor
    @Test func purrRendersOnBackgroundThread() async throws {
        let engine = AVAudioEngine()
        let format = AVAudioFormat(standardFormatWithSampleRate: 44_100, channels: 1)!
        try engine.enableManualRenderingMode(.offline, format: format, maximumFrameCount: 512)
        let purr = PurrGenerator()
        purr.volume = 1
        purr.setPlaying(true)
        let node = PurrGenerator.makeNode(generator: purr, sampleRate: 44_100)
        engine.attach(node)
        engine.connect(node, to: engine.mainMixerNode, format: format)
        try engine.start()
        let e = engine
        let peak: Float = await withCheckedContinuation { cont in
            Thread.detachNewThread {
                let buffer = AVAudioPCMBuffer(pcmFormat: e.manualRenderingFormat, frameCapacity: 512)!
                var peak: Float = 0
                for _ in 0..<120 {
                    _ = try? e.renderOffline(512, to: buffer)
                    let p = buffer.floatChannelData![0]
                    for i in 0..<Int(buffer.frameLength) { peak = max(peak, abs(p[i])) }
                }
                cont.resume(returning: peak)
            }
        }
        #expect(peak > 0.001)
    }
}
