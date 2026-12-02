import Foundation

public extension BehaviorCatalog {
    /// The cat as it ships: the core cat plus its feature modules (`Modules/`).
    static let standard = CatalogBuilder.build(standardModules)

    /// The modules the cat ships with, core first.
    static var standardModules: [any BehaviorModule] {
        [CoreModule(), SleepModule(), IdleLifeModule(), PettingModule(), ReactionsModule(), BreakRemindersModule(), PopcornModule(), HeadphonesModule(), ChristmasModule(), NewYearModule(), DozingModule(), KeyboardBacklightModule(), RoutinesModule()]
    }

    /// The switchable features in the order Settings › Behavior shows them: the absent cat (sleep,
    /// routines), the cat with you, the scene, then the seasons. The catalog's own order (which sets
    /// how parts run) stays as it is.
    var settingsOrder: [any BehaviorModule] {
        let order: [ModuleID] = [.sleep, .routines, .idleLife, .petting, .reactions, .dozing, .breakReminders,
                                 .popcorn, .headphones, .keyboardBacklight, .christmas, .newYear]
        let features = modules.filter(\.switchable)
        let rank = { (m: any BehaviorModule) in order.firstIndex(of: m.id) ?? order.count }
        return features.enumerated().sorted { (rank($0.element), $0.offset) < (rank($1.element), $1.offset) }.map(\.element)
    }

    /// The core senses: keyboard, pointer, system (idle times, Secure Input, bedtime) and requests
    /// (nap, drag, a requested activity).
    static let standardProjections: [any Projection] = [
        KeyboardProjection(), PointerProjection(), SystemProjection(), RequestsProjection(),
    ]
}
