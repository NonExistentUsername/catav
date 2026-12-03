import Foundation
import Testing
import MacShell

/// The app's polled sensors: read only while wanted, at once when they become wanted, changes only.
@MainActor
@Suite struct SenseLoopTests {
    /// A sensor whose readings are scripted, and a log of what reached the cat.
    final class Rig<R: Equatable> {
        var readings: [R]
        var reads = 0
        var sent: [any Stimulus] = []
        init(_ readings: [R]) { self.readings = readings }
        func read() -> R {
            reads += 1
            return readings.count > 1 ? readings.removeFirst() : readings[0]
        }
    }

    struct Reading: Stimulus, Equatable { static let type = "reading"; let value: Int }
    struct Playing: Stimulus, Equatable { static let type = "playing"; let on: Bool }

    private func loop<R>(_ rig: Rig<R>, every: Int, wanted: @escaping @MainActor (ModuleSettings, Bool) -> Bool,
                         changed: @escaping (R?, R) -> Bool = { $0 != $1 }, stimulus: @escaping (R) -> any Stimulus,
                         off: R? = nil) -> SenseLoop {
        let l = SenseLoop { rig.sent.append($0) }
        l.add(PolledSense(every: every, wanted: wanted, read: { rig.read() }, changed: changed, stimulus: stimulus, offReading: off))
        return l
    }

    @Test func readsOnlyWhileWanted() {
        let rig = Rig([1])
        var want = false
        let l = loop(rig, every: 2, wanted: { _, _ in want }, stimulus: { Reading(value: $0) })
        for _ in 0..<10 { l.tick(settings: ModuleSettings(), catOnScreen: true) }
        #expect(rig.reads == 0)
        want = true
        for _ in 0..<6 { l.tick(settings: ModuleSettings(), catOnScreen: true) }
        #expect(rig.reads == 3)   // at once, then every 2 ticks
    }

    @Test func sendsOnlyChanges() {
        let rig = Rig([1, 1, 2])
        let l = loop(rig, every: 1, wanted: { _, _ in true }, stimulus: { Reading(value: $0) })
        for _ in 0..<3 { l.tick(settings: ModuleSettings(), catOnScreen: true) }
        #expect(rig.sent.compactMap { ($0 as? Reading)?.value } == [1, 2])
    }

    @Test func becomingWantedReadsAtOnce() {
        let rig = Rig([1])
        var tick = 0
        let l = loop(rig, every: 4, wanted: { _, _ in tick >= 3 }, stimulus: { Reading(value: $0) })
        while tick < 3 { l.tick(settings: ModuleSettings(), catOnScreen: true); tick += 1 }
        #expect(rig.reads == 0)
        l.tick(settings: ModuleSettings(), catOnScreen: true)   // tick 3: wanted now
        #expect(rig.reads == 1)
    }

    @Test func hidingTheCatSendsTheOffReadingOnce() {
        let rig = Rig([true])
        let l = loop(rig, every: 4, wanted: { _, onScreen in onScreen }, stimulus: { Playing(on: $0) }, off: false)
        l.tick(settings: ModuleSettings(), catOnScreen: true)
        for _ in 0..<5 { l.tick(settings: ModuleSettings(), catOnScreen: false) }
        #expect(rig.sent.compactMap { ($0 as? Playing)?.on } == [true, false])
        let readsBefore = rig.reads
        l.tick(settings: ModuleSettings(), catOnScreen: true)   // shown again: read at once
        #expect(rig.reads == readsBefore + 1)
        #expect(rig.sent.compactMap { ($0 as? Playing)?.on } == [true, false, true])
    }

    @Test func comingBackReportsTheFirstReadingEvenIfUnchanged() {
        let rig = Rig([Optional(0.5)])
        var want = true
        let l = loop(rig, every: 2, wanted: { _, _ in want }, changed: KeyboardBacklightModule.shouldReport,
                     stimulus: { KeyboardBacklightChanged(level: $0) })
        l.tick(settings: ModuleSettings(), catOnScreen: true)
        want = false
        for _ in 0..<3 { l.tick(settings: ModuleSettings(), catOnScreen: true) }
        #expect(rig.sent.count == 1)   // nothing sent while unwanted (no off reading)
        want = true
        l.tick(settings: ModuleSettings(), catOnScreen: true)
        #expect(rig.sent.compactMap { ($0 as? KeyboardBacklightChanged)?.level } == [0.5, 0.5])
    }
}
