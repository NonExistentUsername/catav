import CoreGraphics
import Foundation
import Testing
@testable import CatKit

/// A module fact: the type names of the stimuli a test projection saw, in order.
private struct SeenStimuli: Fact {
    var names: [String] = []
    static let initial = SeenStimuli()
}

private struct RecordingProjection: Projection {
    func receive(_ stimulus: any Stimulus, _ facts: inout BrainFacts, at t: TimeInterval) {
        facts[SeenStimuli.self].names.append(String(describing: type(of: stimulus)))
    }
}

@Suite struct StimulusTests {
    func brain(_ catalog: BehaviorCatalog = .standard) -> CatBrain {
        CatBrain(geometry: .make(.ansi), config: BrainConfig(), seed: 42, start: 0, catalog: catalog)
    }

    @Test func stimuliCarryNoText() {   // Review Focus 5
        let samples: [any Stimulus] = [
            KeyInput(KeyEvent(kind: .down, code: .a, characters: "a", time: 0)),
            PointerMoved(point: CGPoint(x: 1, y: 2), overCat: true),
            ActivityReport(sinceAnyInput: 1, sinceKeyboard: 2),
            SecureInputChanged(on: true),
            BedtimeChanged(on: true),
            NapRequested(),
            ModifiersReported(modifiers: [.shift]),
            TransientInputReset(),
            DragBegan(),
            DragEnded(),
            ActivityRequested(activity: .wave),
            VideoPlayingChanged(on: true),
            HeadphonesChanged(on: true),
            KeyboardBacklightChanged(level: 0.4),
            LocalTime(month: 12, day: 24, secondsIntoDay: 0, southern: false),
            ActivityStarted(activity: .groom),
        ]
        for s in samples {
            let strings = Mirror(reflecting: s).children.filter { $0.value is String }.map { $0.label ?? "?" }
            #expect(strings.isEmpty, "\(type(of: s)) carries text in \(strings)")
        }
    }

    @Test func keyInputKnowsWhetherItTypesText() {
        #expect(KeyInput(KeyEvent(kind: .down, code: .a, characters: "a", time: 0)).typesText)
        #expect(!KeyInput(KeyEvent(kind: .down, code: .a, characters: "a", modifiers: [.command], time: 0)).typesText)
        #expect(!KeyInput(KeyEvent(kind: .down, code: .return, characters: "\r", time: 0)).typesText)
    }

    @Test func landingOnlyAfterARealDrag() {   // Review Focus 2
        let b = brain()
        _ = b.tick(at: 1)
        b.receive(DragEnded(), at: 1.1)
        #expect(!b.tick(at: 1.2).gestures.contains(.landing))
        b.receive(DragBegan(), at: 1.3)
        _ = b.tick(at: 1.4)
        b.receive(DragEnded(), at: 1.5)
        let landings = b.tick(at: 1.6).gestures.filter { $0 == .landing }
        #expect(landings.count == 1)
    }

    @Test func secureInputReleasesHoldsOnlyOnTheRisingEdge() {   // Review Focus 2
        let b = brain()
        let shiftDown = KeyInput(KeyEvent(kind: .flagsChanged(isDown: true), code: .leftShift, modifiers: [.shift], time: 0))
        func shiftReleases(_ out: BrainOutput) -> Int {
            out.pawCommands.filter { if case .release(_, code: .leftShift) = $0 { true } else { false } }.count
        }
        b.receive(shiftDown, at: 1)
        _ = b.tick(at: 1.01)
        b.receive(SecureInputChanged(on: true), at: 1.1)
        #expect(shiftReleases(b.tick(at: 1.11)) == 1)
        b.receive(shiftDown, at: 1.15)   // ⇧ held again, so a repeated "on" would have something to release
        _ = b.tick(at: 1.16)
        b.receive(SecureInputChanged(on: true), at: 1.2)
        #expect(shiftReleases(b.tick(at: 1.21)) == 0)
    }

    @Test func aCustomProjectionSeesEveryStimulus() {
        let b = brain(.standard.adding(projection: RecordingProjection()))
        b.receive(KeyInput(KeyEvent(kind: .down, code: .a, characters: "a", time: 1)), at: 1)
        b.receive(PointerMoved(point: CGPoint(x: 10, y: 10), overCat: false), at: 1.1)
        #expect(b.facts[SeenStimuli.self].names == ["KeyInput", "PointerMoved"])
    }

    @MainActor @Test func theViewSendsBedtimeChangedOnlyOnAChange() {
        let v = CatView(geometry: .make(.ansi), theme: .ink, config: BrainConfig(), clock: .manual,
                        catalog: .standard.adding(projection: RecordingProjection()))
        for on in [false, false, true, true] { v.bedtime = on }
        #expect(v.brain.facts[SeenStimuli.self].names.filter { $0 == "BedtimeChanged" }.count == 1)
    }
}
