import Foundation

public extension BehaviorCatalog {
    /// The cat as it ships: the core cat plus its feature modules (`Modules/`).
    static let standard = CatalogBuilder.build(standardModules)

    /// The modules the cat ships with, core first.
    static var standardModules: [any BehaviorModule] {
        [CoreModule(), SleepModule(), IdleLifeModule(), PettingModule(), ReactionsModule(), BreakRemindersModule(), PopcornModule(), HeadphonesModule(), ChristmasModule(), NewYearModule(), DozingModule(), KeyboardBacklightModule(), RoutinesModule()]
    }

    /// The core senses: keyboard, pointer, system (idle times, Secure Input, bedtime) and requests
    /// (nap, drag, a requested activity).
    static let standardProjections: [any Projection] = [
        KeyboardProjection(), PointerProjection(), SystemProjection(), RequestsProjection(),
    ]
}
