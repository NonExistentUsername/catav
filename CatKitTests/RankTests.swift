import Foundation
import Testing
@testable import CatKit

/// Moods ranked by relation: a mood says what it beats and yields to; the tree numbers them.
@Suite struct RankTests {
    private static let x = Mode("x"), y = Mode("y"), z = Mode("z")
    private static let specs = [ModeSpec(id: .cat), ModeSpec(id: x, parent: .cat), ModeSpec(id: y, parent: .cat),
                                ModeSpec(id: z, parent: .cat)]
    private static let never = When("never") { _, _ in false }

    private func to(_ m: Mode, _ rank: Rank) -> Transition { Transition(to: m, when: Self.never, rank: rank) }
    private func problems(_ t: [Transition]) -> [String] { ModeTree.problems(specs: Self.specs, transitions: t) }
    private func priorities(_ t: [Transition]) -> [String: Int] {
        Dictionary(uniqueKeysWithValues: ModeTree(specs: Self.specs, transitions: t).transitions.map { ($0.to.name, $0.priority.value) })
    }

    @Test func relationsOrderABand() {
        let t = [to(Self.x, .ambient.above(Self.y)), to(Self.y, .ambient.above(Self.z)), to(Self.z, Rank(.ambient))]
        #expect(problems(t).isEmpty)
        #expect(priorities(t) == ["z": 300, "y": 310, "x": 320])
    }

    @Test func anUnorderedPairIsReported() {
        #expect(problems([to(Self.x, Rank(.ambient)), to(Self.y, Rank(.ambient))]) == ["x and y (band 300): say which wins"])
    }

    @Test func aCycleIsReported() {
        #expect(problems([to(Self.x, .ambient.above(Self.y)), to(Self.y, .ambient.above(Self.x))])
                == ["ranks cycle in band 300 through x"])
    }

    @Test func aRelationToAnAbsentEntryIsReported() {
        // y is a mode of this tree but has no ranked entry in band 300 (its entry is in another band).
        #expect(problems([to(Self.x, .ambient.above(Self.y)), to(Self.y, Rank(.rest))])
                == ["x ranks against y, which has no entry in band 300"])
    }

    @Test func ranksLiveBesideFixedNumbers() {
        let t = [to(Self.x, Rank(.ambient)), Transition(to: Self.y, when: Self.never, priority: .ambient - 40)]
        #expect(problems(t).isEmpty)
        #expect(priorities(t) == ["x": 300, "y": 260])
    }

    /// A fixed number among a band's ranked entries would silently move as the band's numbering
    /// changes (a new entry, a new relation): it's reported.
    @Test func aFixedNumberAmongRankedEntriesIsReported() {
        let t = [to(Self.x, Rank(.ambient)), Transition(to: Self.y, when: Self.never, priority: .ambient + 35)]
        #expect(problems(t) == ["y has a fixed priority 335 among band 300's ranked entries: rank it instead"])
    }

    /// A catalog without a feature still orders the rest: relations to its absent moods are moot.
    @Test func switchesDoNotReorder() {
        for absent in [ModuleID.popcorn, .routines, .newYear] {
            let modules = BehaviorCatalog.standardModules.filter { $0.id != absent }
            #expect(CatalogBuilder.problems(modules).isEmpty, "without \(absent)")
            let order = CatalogBuilder.build(modules).modes.transitions.map(\.to)
                .filter { [.asleep, .routine, .watchingVideo, .newYearsEve].contains($0) }
            let expected: [Mode] = [.asleep, .asleep, .newYearsEve, .watchingVideo, .routine, .asleep]
            #expect(order == expected.filter { order.contains($0) }, "without \(absent)")
        }
    }

    @Test func theStandardOrderIsKept() {
        let expected: [Mode] = [.dragged, .asleep, .coveringEyes, .asleep, .petting, .breakNudge, .dozingAtKeys, .typing,
                                .newYearsEve, .watchingVideo, .routine, .asleep, .batteryFlat, .listeningWithHeadphones, .listening,
                                .drowsy, .batteryLow, .idle]
        #expect(BehaviorCatalog.standard.modes.transitions.map(\.to) == expected)
    }
}
