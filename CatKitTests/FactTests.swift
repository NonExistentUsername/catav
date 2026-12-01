import Foundation
import Testing
@testable import CatKit

struct Mood: Fact {
    var level = 0
    static let initial = Mood()
}

@Suite struct FactTests {
    @Test func moduleFactsDefaultAndStore() {
        var f = BrainFacts(config: BrainConfig(), start: 0)
        #expect(f[Mood.self].level == 0)
        f[Mood.self].level = 3
        #expect(f[Mood.self].level == 3)
    }
}
