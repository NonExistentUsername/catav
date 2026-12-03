import AppKit
import Foundation
import ImageIO
import QuartzCore
import Testing
@_spi(Probe) @testable import MacShell

// Previews, portraits and demo typing on the Rust core. The portrait, a preview's skip and the
// demo keys are held to CatKit's, 1.0.0's Swift engine, by their recorded copies
// (`RecordedAnswers`): `Fixtures/PreviewTests.<test>.json`, and CatKit's portraits as PNGs.

@MainActor
@Suite struct PreviewTests {
    /// A player of one of the catalog's scenes, with none of the person's options.
    func player(_ id: String, of module: MacShell.ModuleID) throws -> MacShell.PreviewPlayer {
        let preview = try #require(MacShell.BehaviorCatalog.standard.module(module)?.previews.first { $0.id == id })
        let player = MacShell.PreviewPlayer(preview, of: module, options: MacShell.ModuleSettings(), theme: .ink,
                                            geometry: .make(.ansi))
        return try #require(player)
    }

    /// Whether a text layer under the view shows exactly `s`.
    func showing(_ view: MacShell.CatView, _ s: String) -> Bool {
        tree(view.layer!).contains { ($0 as? CATextLayer)?.string as? String == s }
    }

    // MARK: - Previews

    /// Ported from CatKit: once its owner lets go (a stage closed), nothing keeps the player or its
    /// view alive, and the core's handle goes with the view.
    @Test func playerIsReleasedWithItsView() throws {
        weak var p: MacShell.PreviewPlayer?
        weak var v: MacShell.CatView?
        try autoreleasepool {   // AppKit autoreleases views; the pool shows what's left is a real retain
            let pl = try player("garland", of: .newYear)
            pl.start()
            for i in 1...30 { pl.view.tick(at: Double(i) / 30) }
            p = pl
            v = pl.view
        }
        #expect(p == nil)
        #expect(v == nil)
    }

    /// Ported from CatKit, its live-clock half (the skip itself is the core's: the preview contract
    /// and `skip_rejects_infinity`): after `start()` the view's display-link frames go on from the
    /// skipped time, in real time, not from the view's age.
    @Test func liveSkipContinuesFromTheSkippedTime() throws {
        // CatKit's skip of Sleep's "wake" scene.
        let skip = try #require(try RecordedAnswers.load("PreviewTests.liveSkipContinuesFromTheSkippedTime", as: [String: Double].self)["skip"])
        #expect(skip > 10)
        let pl = try player("wake", of: .sleep)
        pl.start()
        pl.view.tickLive()
        let first = try #require(pl.view.sessionTime)
        // The first frame moves the scene on by the view's age, at most a frame's 0.1 s.
        #expect(first >= skip && first <= skip + 0.1 + 1e-9, "\(first)")
        Thread.sleep(forTimeInterval: 0.03)
        pl.view.tickLive()
        let second = try #require(pl.view.sessionTime)
        #expect(second - first >= 0.03 - 1e-3 && second - first <= 0.1 + 1e-9, "\(second - first)")
        #expect(!pl.isDone)
    }

    /// `start()` puts the skip's pose on the view's layers at once, before any display-link frame,
    /// and the view is drawn again when it's laid out at the stage's size: Settings makes a new
    /// view for every Replay and scene switch, and none shows a blank frame, or one drawn at the
    /// view's first size (key labels fade on small cats).
    @Test func startShowsTheSkipsPoseWithoutAFrame() throws {
        let pl = try player("wake", of: .sleep)
        #expect(pl.view.layerCount == 0, "nothing is drawn before the skip")
        pl.start()
        #expect(pl.view.sessionTime == nil, "no frame was stepped")
        #expect(pl.view.layerCount > 0)
        #expect(!(pl.view.canvasLayer.sublayers ?? []).isEmpty)
        let atFirstSize = keyLabels(pl.view)
        pl.view.frame = CGRect(x: 0, y: 0, width: 320, height: 320 * 172 / 200)
        pl.view.layout()
        #expect(keyLabels(pl.view) != atFirstSize, "drawn again at 320 pt")
        // The next frame goes on from that tree.
        pl.view.tick(at: 1.0 / 30)
        #expect(pl.view.layerCount > 0)
    }

    /// A scene plays to its end on the view's frames, the person's options reaching it on the way:
    /// the wake scene's cat sleeps, wakes with a start at its key, and the scene is done.
    @Test func aSceneIsDoneAtItsEnd() throws {
        let pl = try player("wake", of: .sleep)
        pl.start()
        #expect(!pl.isDone)
        var options = MacShell.ModuleSettings()
        options.set(.sleep, on: false)
        pl.setOptions(options)
        // The scene is 6 s after its 31 s skip; frames at 30 fps on the view's clock.
        for i in 1...200 { pl.view.tick(at: Double(i) / 30) }
        #expect(pl.isDone)
        #expect(pl.view.mode != MacShell.Mode.asleep)
        // The sandbox's config isn't the view's to change.
        var other = MacShell.BrainConfig()
        other.mirroringPaused = true
        pl.view.config = other
        #expect(pl.view.config != other)
    }

    // MARK: - Portraits

    /// The Ink portrait (Settings' swatches and avatars) against CatKit's (recorded as
    /// `PreviewTests.portraitMatchesCatKit.<px>.png`, its pixels exactly), at 88 px and at
    /// Settings' 104: the same crop of the same cat, each channel within 8/255 over the parity
    /// metric's 2×2 blocks (`catav_draw::parity`, step 3), the mean within 0.25/255, and at 104 px
    /// every pixel within 8/255. The crop, (56, 12, 88, 88) in canvas units, ends above the
    /// keyboard (y 108), so it holds no text. (At 88 px one pixel of 7 744 differs by 26/255,
    /// where two antialiased edges meet at the cheek, its 2×2 block by 6.25; the other 50 that
    /// differ do by at most 4.)
    @Test func portraitMatchesCatKit() throws {
        for px in [88, 104] as [CGFloat] {
            let old = Pixels(try #require(try Self.png("PreviewTests.portraitMatchesCatKit.\(Int(px)).png")))
            // Every pixel CatKit drew (at 104 px its crop rounds out to 105).
            #expect(old.width == old.height && old.width * old.height == (px == 88 ? 7_744 : 11_025))
            let new = Pixels(try #require(MacShell.CatView.portrait(theme: .ink, pixels: px)))
            try #require(new.width == old.width && new.height == old.height, "\(px) px")
            let d = Difference(old, new)
            #expect(d.worstBlock <= 8, "\(px) px: 2×2 block channel difference \(d.worstBlock)/255")
            #expect(d.mean <= 0.25, "\(px) px: mean channel difference \(d.mean)/255")
            if px == 104 { #expect(d.worstPixel <= 8, "\(px) px: channel difference \(d.worstPixel)/255") }
            #expect(new.opaqueFraction > 0.2, "\(px) px: the cat is drawn")
        }
        let small = try #require(MacShell.CatView.portrait(theme: .ink, pixels: 88))
        #expect(small.width == 88 && small.height == 88)
    }

    // MARK: - Demo typing

    /// Demo typing (Settings' and onboarding's cat) presses CatKit's demo keys, through the core:
    /// 0.8 s after the text is set, per character with a demo key a key down and its key up 0.07 s
    /// later, 0.13–0.24 s apart, and 0.2 s more over a character without one. The cat types and the
    /// key pops up; the text loops; no text, no keys.
    @Test func demoTypingPressesDemoKeys() throws {
        let recorded = try RecordedAnswers.load("PreviewTests.demoTypingPressesDemoKeys", as: [DemoKey].self)
        #expect(recorded.count == 23)
        let characters = Array("aZ09 \n\t-=[];',./\\`€éЙ🐈" + "\r\n")
        #expect(characters.map(String.init) == recorded.map(\.character))
        for (ch, o) in zip(characters, recorded) {
            #expect(MacShell.DemoKeys.code(for: ch) == o.code, "\(ch.unicodeScalars.map(\.value))")
        }
        func key(_ ch: Character) throws -> UInt16 { try #require(MacShell.DemoKeys.code(for: ch)) }
        let (j, space, k, ret) = (try key("j"), try key(" "), try key("k"), try key("\n"))

        let view = MacShell.CatView(geometry: .make(.ansi), theme: .ink, config: MacShell.BrainConfig(), seed: 7)
        view.frame = CGRect(x: 0, y: 0, width: 240, height: 206)
        view.layout()
        view.tick(at: 0)
        view.demoText = "j k€\n"
        view.tick(at: 0.79)
        #expect(view.demoQueue.isEmpty, "nothing before 0.8 s")
        view.tick(at: 0.8)
        // The first key went down at 0.8; the rest wait their time.
        let queue = view.demoQueue
        #expect(queue.map(\.event.code) == [j, space, space, k, k, ret, ret])
        #expect(queue.map(\.event.kind) == [.up, .down, .up, .down, .up, .down, .up])
        #expect(queue.map(\.event.characters) == ["j", " ", " ", "k", "k", "\n", "\n"])
        #expect(queue.map(\.at) == queue.map(\.event.time))
        if queue.count == 7 {
            #expect(abs(queue[0].at - 0.87) < 1e-9)
            let gaps = [queue[1].at - 0.8, queue[3].at - queue[1].at, queue[5].at - queue[3].at]
            #expect((0.13...0.24).contains(gaps[0]) && (0.13...0.24).contains(gaps[1]), "\(gaps)")
            #expect((0.33...0.44).contains(gaps[2]), "€ adds 0.2 s: \(gaps)")
            #expect(abs(queue[2].at - queue[1].at - 0.07) < 1e-9)
        }

        var t = 0.8, typed = false, popped = false
        while !view.demoQueue.isEmpty, t < 3 {
            t += 1.0 / 60
            view.tick(at: t)
            typed = typed || view.mode == MacShell.Mode.typing
            popped = popped || showing(view, "j")
        }
        #expect(view.demoQueue.isEmpty)
        #expect(typed, "the cat didn't type")
        #expect(popped, "no pop-up for the demo key")

        // It loops, 2.2 s after the text's last key.
        var looped = false
        while !looped, t < 6 {
            t += 1.0 / 30
            view.tick(at: t)
            looped = !view.demoQueue.isEmpty
        }
        #expect(looped)

        // No text: the queue goes, and nothing is typed.
        view.demoText = nil
        #expect(view.demoQueue.isEmpty)
        for _ in 0..<150 {
            t += 1.0 / 30
            view.tick(at: t)
            #expect(view.demoQueue.isEmpty)
        }
    }

    /// A character and CatKit's demo key for it.
    struct DemoKey: Codable {
        var character: String
        var code: KeyCode?
    }

    /// A recorded image.
    static func png(_ file: String) throws -> CGImage? {
        let source = try #require(CGImageSourceCreateWithData(RecordedAnswers.data(file) as CFData, nil))
        return CGImageSourceCreateImageAtIndex(source, 0, nil)
    }

    /// `demoKeyInterval` sets demo typing's pace: one value is a steady one (the energy probe's
    /// `typing` preset types at 8 keys/s).
    @Test func demoTypingKeepsAGivenPace() {
        let view = MacShell.CatView(geometry: .make(.ansi), theme: .ink, config: MacShell.BrainConfig(), seed: 7)
        view.tick(at: 0)
        view.demoKeyInterval = 0.125...0.125
        view.demoText = "abcd"
        view.tick(at: 0.8)
        let downs = view.demoQueue.filter { $0.event.kind == .down }.map(\.at)
        let expected = [0.925, 1.05, 1.175]
        #expect(downs.count == expected.count && zip(downs, expected).allSatisfy { abs($0 - $1) < 1e-9 }, "\(downs)")
    }
}

/// How two images of one size differ, in levels of 255: the largest channel difference of any
/// pixel, and of any 2×2 block's averages (the parity metric's smoothing; a block at an odd edge
/// is what's left of it), and the mean absolute channel difference.
struct Difference {
    let worstPixel: Int
    let worstBlock: Double
    let mean: Double

    init(_ a: Pixels, _ b: Pixels) {
        var worstPixel = 0, worstBlock = 0.0, total = 0
        for by in stride(from: 0, to: a.height, by: 2) {
            for bx in stride(from: 0, to: a.width, by: 2) {
                var sum = [0, 0, 0, 0], n = 0
                for y in by..<min(by + 2, a.height) {
                    for x in bx..<min(bx + 2, a.width) {
                        for (c, (p, q)) in zip(a.rgba(x: x, y: y), b.rgba(x: x, y: y)).enumerated() {
                            let d = Int(p) - Int(q)
                            sum[c] += d
                            total += abs(d)
                            worstPixel = max(worstPixel, abs(d))
                        }
                        n += 1
                    }
                }
                worstBlock = max(worstBlock, Double(sum.map(abs).max() ?? 0) / Double(n))
            }
        }
        self.worstPixel = worstPixel
        self.worstBlock = worstBlock
        mean = Double(total) / Double(a.width * a.height * 4)
    }
}
