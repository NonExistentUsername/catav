import CoreGraphics
import Foundation
import Testing
@testable import CatKit

@Suite struct PopcornTests {
    private func bucket(_ f: TestCat.Frame) -> PropState? { f.output.props.first { $0.id == .popcornBucket } }
    private func frame(_ cat: TestCat, at t: TimeInterval) -> TestCat.Frame { cat.frames.min { abs($0.t - t) < abs($1.t - t) }! }

    @Test func sessionSurvivesShortGapsAndEndsAfterTwentySeconds() {   // Review Focus 1
        let cat = TestCat(fps: 10)
        cat.send(VideoPlayingChanged(on: true), at: 1)
        cat.send(VideoPlayingChanged(on: false), at: 10)
        cat.send(VideoPlayingChanged(on: true), at: 25)
        cat.send(VideoPlayingChanged(on: false), at: 40)
        cat.run(until: 61)
        #expect(frame(cat, at: 3.9).output.mode != .watchingVideo)
        #expect(bucket(frame(cat, at: 3.9)) == nil)
        #expect(frame(cat, at: 4).output.mode == .watchingVideo)
        #expect(bucket(frame(cat, at: 4)) != nil)
        #expect(cat.frames.filter { $0.t >= 4 && $0.t < 59.9 }.allSatisfy { $0.output.mode == .watchingVideo && bucket($0) != nil })
        #expect(bucket(frame(cat, at: 59.9)) != nil)
        #expect(bucket(frame(cat, at: 60.1)) == nil)
        #expect(frame(cat, at: 60.1).output.mode != .watchingVideo)
    }

    @Test func snackingPaceAndRefill() {   // Review Focus 3
        let cat = TestCat(fps: 10)
        cat.send(VideoPlayingChanged(on: true), at: 0)
        cat.run(until: 340)
        let snacks = cat.frames.compactMap { f in f.output.startedActivity.map { (t: f.t, a: $0) } }
        #expect(snacks.first?.a == .eatPopcorn)
        #expect(abs((snacks.first?.t ?? 0) - 30) < 0.05)
        #expect(snacks.count > 16)
        #expect(snacks.prefix(15).allSatisfy { $0.a == .eatPopcorn })
        #expect(snacks[15].a == .refillPopcorn)
        #expect(snacks[16].a == .eatPopcorn)
        let gaps: [Double] = zip(snacks.dropFirst(), snacks).prefix(14).map { $0.t - $1.t }
        let longest: Double = 25 * 1.15 + 1.6 + 0.1
        #expect(gaps.allSatisfy { $0 <= longest })
        let early: Double = gaps.prefix(3).reduce(0, +) / 3
        let late: Double = gaps.suffix(3).reduce(0, +) / 3
        #expect(late > early + 8)
        // The fill counts down a piece per bite, is empty before the refill and full after it.
        #expect(bucket(frame(cat, at: 29.9))?.fill == 1)
        #expect(abs((bucket(frame(cat, at: snacks[0].t + 0.1))?.fill ?? 0) - 14.0 / 15) < 1e-9)
        #expect(bucket(frame(cat, at: snacks[15].t - 0.1))?.fill == 0)
        #expect(bucket(frame(cat, at: snacks[15].t + 0.1))?.fill == 1)
        // The bucket goes for a refill soon after it empties.
        #expect(snacks[15].t - snacks[14].t < 5)
    }

    @Test func bucketStaysThroughInterruptions() {   // Review Focus 2
        let cat = TestCat(fps: 10)
        cat.send(VideoPlayingChanged(on: true), at: 0)
        cat.type("watching", from: 40, every: 0.2)
        cat.stroke(from: 50, to: 51)
        cat.run(until: 52)
        let typing = cat.frames.filter { $0.t >= 40.1 && $0.t <= 41.4 }
        #expect(typing.allSatisfy { $0.output.mode == .typing && bucket($0) != nil })
        #expect(Set(typing.compactMap { bucket($0)?.fill }).count == 1)
        #expect(frame(cat, at: 51).output.mode == .petting)
        #expect(bucket(frame(cat, at: 51)) != nil)

        let napper = TestCat(fps: 10)
        napper.nap(at: 1)
        napper.send(VideoPlayingChanged(on: true), at: 2)
        napper.run(until: 8)
        #expect(napper.mode == .asleep)
        #expect(bucket(frame(napper, at: 4.9)) == nil)
        #expect(bucket(frame(napper, at: 5)) != nil)
    }

    @Test func napNowWinsOverWatching() {   // Final review: Nap Now was ignored during a video
        let cat = TestCat(fps: 10)
        cat.send(VideoPlayingChanged(on: true), at: 0)
        cat.nap(at: 10)
        cat.run(until: 12)
        #expect(frame(cat, at: 11).output.mode == .asleep)
        #expect(bucket(frame(cat, at: 11)) != nil)
    }

    @Test func shortClipsBringNoBucket() {   // Final review: a 2 s clip brought the bucket for ~20 s
        let cat = TestCat(fps: 10)
        cat.send(VideoPlayingChanged(on: true), at: 0)
        cat.send(VideoPlayingChanged(on: false), at: 2)
        cat.run(until: 25)
        #expect(!cat.frames.contains { bucket($0) != nil || $0.output.mode == .watchingVideo })
    }

    @Test func switchingPopcornOffTakesTheBucketAwayNow() {   // Final review: it took 20 s
        let cat = TestCat(fps: 10)
        cat.send(VideoPlayingChanged(on: true), at: 0)
        var off = BrainConfig()
        off.modules.set(.popcorn, on: false)
        cat.set(off, at: 40)
        cat.send(VideoPlayingChanged(on: false), at: 40)   // as the app does when popcorn turns off
        cat.run(until: 41)
        #expect(bucket(frame(cat, at: 39.9)) != nil)
        #expect(bucket(frame(cat, at: 40.1)) == nil)
        #expect(frame(cat, at: 40.1).output.mode != .watchingVideo)
    }

    @Test func watchingKeepsTheCatAwake() {
        let cat = TestCat(fps: 5)
        cat.send(VideoPlayingChanged(on: true), at: 0)
        cat.run(until: 600)
        #expect(cat.mode == .watchingVideo)
        #expect(!cat.frames.contains { $0.output.mode == .asleep })
    }

    @Test func heapLowersInThreeStages() {
        let stages = (0...15).map { PopcornBucketDrawing.stage(Double($0) / 15) }
        #expect(stages == [2, 2, 2, 2, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0])
    }

    @Test func traceExplainsPopcorn() {
        let cat = TestCat(fps: 10, tracing: true)
        cat.send(VideoPlayingChanged(on: true), at: 0)
        cat.run(until: 31)
        let lines = cat.frames.flatMap(\.output.decisions).map(\.description)
        #expect(lines.contains("mode idle → watchingVideo (420 WatchingVideo)"))
        #expect(lines.contains("started eatPopcorn"))
    }

    @Test func popcornMotionRefillsBehindTheKeyboardAndHoldsAKernel() {
        let cat = TestCat(fps: 30)
        cat.send(VideoPlayingChanged(on: true), at: 0)
        cat.run(until: 33)
        let snack = cat.frames.first { $0.output.startedActivity == .eatPopcorn }!.t
        let poses = cat.frames.filter { $0.t >= snack && $0.t <= snack + 1.6 }
            .compactMap { f in f.pose.props.first { $0.id == .popcornBucket }.map { (f.t - snack, $0) } }
        #expect(poses.contains { $0.1.holding })
        #expect(poses.filter { $0.0 < 0.2 || $0.0 > 1.3 }.allSatisfy { !$0.1.holding })

        // A refill drops the bucket out of sight and brings it back up.
        let refill = TestCat(fps: 30)
        refill.send(VideoPlayingChanged(on: true), at: 0)
        refill.play(.refillPopcorn, at: 5)
        refill.run(until: 7)
        let start = refill.frames.first { $0.output.startedActivity == .refillPopcorn }!.t
        let drops = refill.frames.filter { $0.t >= start && $0.t <= start + 1.2 }
            .compactMap { f in f.pose.props.first { $0.id == .popcornBucket }?.drop }
        #expect((drops.max() ?? 0) >= 38)
        #expect((drops.min() ?? 0) < -1)   // the small bounce above rest as it pops back up
        #expect(abs(drops.last ?? 99) < 0.5)
    }

    @Test func aBiteCutShortShowsNoKernel() {
        let probe = TestCat(fps: 30)
        probe.send(VideoPlayingChanged(on: true), at: 0)
        probe.run(until: 33)
        let snack = probe.frames.first { $0.output.startedActivity == .eatPopcorn }!.t

        let cat = TestCat(fps: 30)
        cat.send(VideoPlayingChanged(on: true), at: 0)
        cat.press(0, at: snack + 0.6)
        cat.run(until: snack + 2)
        let after = cat.frames.filter { $0.t > snack + 0.6 }
        #expect(!after.isEmpty)
        #expect(after.allSatisfy { f in f.pose.props.first { $0.id == .popcornBucket }?.holding != true })
    }

    @Test func aRefillCutShortKeepsTheHeapEmptyUntilTheBucketIsDown() {
        let cat = TestCat(fps: 30)
        cat.send(VideoPlayingChanged(on: true), at: 0)
        cat.play(.refillPopcorn, at: 5)
        cat.run(until: 5.2)
        let start = cat.frames.first { $0.output.startedActivity == .refillPopcorn }!.t
        cat.press(0, at: start + 0.1)
        cat.run(until: start + 1.2)
        func fill(_ f: TestCat.Frame) -> Double? { f.pose.props.first { $0.id == .popcornBucket }?.fill }
        #expect((fill(frame(cat, at: start - 0.1)) ?? 0) > 0)
        let down = cat.frames.filter { $0.t >= start && $0.t < start + 0.44 }
        #expect(!down.isEmpty)
        #expect(down.allSatisfy { fill($0) == 0 })
    }

    @Test func popcornCountsOnActivityStarted() {
        var projection = PopcornProjection()
        var facts = BrainFacts(config: BrainConfig(), start: 0)
        projection.receive(VideoPlayingChanged(on: true), &facts, at: 0)
        projection.receive(ActivityStarted(activity: .eatPopcorn), &facts, at: 30)
        let p = facts[Popcorn.self]
        #expect(p.piecesLeft == 14)
        #expect(p.bites == 1)
        #expect(p.nextSnackAt > 30 + Activity.eatPopcorn.duration)
    }

    @Test func aVideoSessionDoesNotShiftIdlePicks() {
        func run(video: Bool) -> [Activity] {
            var config = BrainConfig()
            config.sleepDelay = 900
            let cat = TestCat(config: config, fps: 10)
            for k in 0..<10 { cat.pointer(CGPoint(x: 10 + Double(k), y: 10), at: Double(k) * 20) }
            if video {
                cat.send(VideoPlayingChanged(on: true), at: 1)
                cat.send(VideoPlayingChanged(on: false), at: 20)
            }
            cat.run(until: 200)
            return cat.startedActivities.filter { $0 != Activity.eatPopcorn && $0 != Activity.refillPopcorn }
        }
        let a = run(video: true)
        let b = run(video: false)
        #expect(a.count >= 3 && a == Array(b.prefix(a.count)))
    }
}
