import CoreGraphics
import Foundation
import Testing
@testable import CatKit

/// Collects the clip events a layer hears, with the time of each.
private final class EventLog: @unchecked Sendable {
    private let lock = NSLock()
    private var items: [(t: TimeInterval, e: ClipEvent)] = []
    func add(_ t: TimeInterval, _ e: ClipEvent) { lock.lock(); items.append((t, e)); lock.unlock() }
    var events: [ClipEvent] { lock.lock(); defer { lock.unlock() }; return items.map(\.e) }
    var timed: [(t: TimeInterval, e: ClipEvent)] { lock.lock(); defer { lock.unlock() }; return items }
}

private struct RecorderLayer: AnimationLayer {
    let log: EventLog
    mutating func clipEvent(_ event: ClipEvent, _ ctx: inout AnimationContext) { log.add(ctx.now, event) }
}

@Suite struct ClipEventTests {
    private static let probeActivity = Activity(name: "probe", weight: 0, sleepyWeight: 0, wakes: false,
                                                clip: ClipSpec("probe") { _ in
        Clip(duration: 1, keys: [ClipKey(0), ClipKey(1)], markers: [ClipMarker(name: "mid", at: 0.5)])
    })

    private func makeCat(_ log: EventLog, fps: Double = 30) -> TestCat {
        let catalog = BehaviorCatalog.standard.adding(Self.probeActivity)
            .adding(layer: LayerSpec(name: "recorder") { _, _ in RecorderLayer(log: log) }, after: "clips")
        return TestCat(catalog: catalog, fps: fps)
    }

    @Test func markersFireOnceEvenWhenAFrameJumpsPastThem() {
        let log = EventLog()
        let cat = makeCat(log, fps: 1.1)   // frames at 0, 0.91, 1.82: one frame jumps over the marker and the end
        cat.play(Self.probeActivity, at: 0)
        cat.run(until: 2)
        #expect(log.events == [.started(Self.probeActivity.clip), .marker(Self.probeActivity.clip, "mid"), .ended(Self.probeActivity.clip, cut: false)])
    }

    @Test func aClipCutShortReportsEndedCut() {
        let log = EventLog()
        let cat = makeCat(log)
        cat.play(Self.probeActivity, at: 0)
        cat.press(0, at: 0.3)
        cat.run(until: 1.5)
        #expect(log.events == [.started(Self.probeActivity.clip), .ended(Self.probeActivity.clip, cut: true)])
    }

    @Test func restartingAClipEndsTheOldOneCut() {
        let log = EventLog()
        let cat = makeCat(log)
        cat.play(Self.probeActivity, at: 0)
        cat.play(Self.probeActivity, at: 0.3)
        cat.run(until: 2)
        #expect(log.events == [.started(Self.probeActivity.clip), .ended(Self.probeActivity.clip, cut: true), .started(Self.probeActivity.clip),
                               .marker(Self.probeActivity.clip, "mid"), .ended(Self.probeActivity.clip, cut: false)])
        let marker = log.timed.first { $0.e == .marker(Self.probeActivity.clip, "mid") }!
        #expect(abs(marker.t - 0.8) < 0.05)
    }
}
