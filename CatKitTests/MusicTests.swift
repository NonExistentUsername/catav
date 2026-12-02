import Foundation
import Testing
@testable import CatKit

/// Music: bobs along to music apps and browsers, not to videos or calls.
@Suite struct MusicTests {
    private func cat() -> TestCat {
        var c = BrainConfig()
        c.sleepDelay = 900
        c.modules.set(.routines, on: false)
        return TestCat(config: c, fps: 10)
    }
    private func audio(musicApp: Bool = false, browser: Bool = false, microphone: Bool = false) -> AudioActivityChanged {
        AudioActivityChanged(activity: AudioActivity(musicApp: musicApp, browser: browser, microphone: microphone))
    }
    private func modes(_ c: TestCat, from: Double, to: Double) -> Set<Mode> {
        Set(c.frames.filter { $0.t >= from && $0.t <= to }.map(\.output.mode))
    }

    @Test func musicAppPlaysAfterFiveSeconds() {
        let c = cat()
        c.send(audio(musicApp: true), at: 1)
        c.run(until: 9)
        #expect(!modes(c, from: 0, to: 5.8).contains(.listening))
        #expect(modes(c, from: 6.3, to: 9) == [.listening])
    }

    @Test func browserAudioCountsWithoutVideoOrCall() {
        let c = cat()
        c.send(audio(browser: true), at: 1)
        c.run(until: 8)
        #expect(modes(c, from: 6.5, to: 8) == [.listening])
    }

    @Test func browserAudioDuringVideoOrCallIsNotMusic() {   // Review Focus 4
        let video = cat()
        video.send(VideoPlayingChanged(on: true), at: 0.5)
        video.send(audio(browser: true), at: 1)
        video.run(until: 10)
        #expect(!modes(video, from: 0, to: 10).contains(.listening))
        let call = cat()
        call.send(audio(browser: true, microphone: true), at: 1)
        call.run(until: 10)
        #expect(!modes(call, from: 0, to: 10).contains(.listening))
    }

    @Test func headphonesSway() {
        let c = cat()
        c.send(HeadphonesChanged(on: true), at: 0.5)
        c.send(audio(musicApp: true), at: 1)
        c.run(until: 9)
        #expect(modes(c, from: 7, to: 9) == [.listeningWithHeadphones])
    }

    @Test func typingWins() {
        let c = cat()
        c.send(audio(musicApp: true), at: 1)
        c.type("hello there", from: 7, every: 0.2)
        c.run(until: 9)
        #expect(modes(c, from: 7.2, to: 8.8).contains(.typing))
        #expect(!modes(c, from: 7.2, to: 8.8).contains(.listening))
    }

    @Test func classifyTheApps() {
        let own = "app.catav.Catav"
        #expect(AudioActivity.classify([("com.spotify.client", true, false)], own: own) == AudioActivity(musicApp: true, browser: false, microphone: false))
        #expect(AudioActivity.classify([("com.google.Chrome.helper", true, false)], own: own).browser)
        #expect(AudioActivity.classify([("us.zoom.xos", false, true)], own: own).microphone)
        #expect(AudioActivity.classify([(own, true, false)], own: own) == .none)
        #expect(AudioActivity.classify([("com.apple.podcasts", true, false)], own: own) == .none)
    }

    /// The video sensor runs for Music too, so a browser video is never mistaken for music with Popcorn off.
    @Test func videoIsWatchedForMusicToo() {
        var s = ModuleSettings()
        s.set(.popcorn, on: false)
        s.set(.music, on: true)
        #expect(VideoSense.wanted(s))
        s.set(.music, on: false)
        #expect(!VideoSense.wanted(s))
        s.set(.popcorn, on: true)
        #expect(VideoSense.wanted(s))
    }

    /// Hours of music shouldn't run the cat at 60 fps: a slow bob is smooth at the calm rate.
    @Test func listeningRunsCalm() {
        for mode in [Mode.listening, .listeningWithHeadphones] {
            let rate = BehaviorCatalog.standard.modes.resolved(mode)[FrameRatePreference.self]
            #expect(rate.preferred <= FrameRatePreference.calm.preferred, "\(mode)")
        }
    }
}
