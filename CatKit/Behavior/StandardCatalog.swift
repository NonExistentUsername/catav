import Foundation

public extension BehaviorCatalog {
    /// The cat as it ships: the core cat plus its feature modules.
    static let standard = PopcornModule.adding(to: core)

    /// The core cat, before feature modules (`Modules/`).
    static let core = BehaviorCatalog(
        modes: .standard,
        activities: [.lookAround, .earTwitch, .groom, .stretch, .yawn, .tailCurl, .sitShift, .slowBlink, .wave],
        clips: [
            .lookAround, .earTwitch, .groom, .stretch, .yawn, .tailCurl, .sitShift, .slowBlink, .wave,
            .startle, .gentleWake, .enterTap, .earsFlat, .landing,
            .settleToSleep, .knead, .bigStretch,
        ],
        layers: LayerSpec.standard,
        projections: standardProjections,
        reactions: standardReactions)

    /// The core senses: keyboard, pointer, system (idle times, Secure Input, bedtime) and requests
    /// (nap, drag, a requested activity).
    static let standardProjections: [any Projection] = [
        KeyboardProjection(), PointerProjection(), SystemProjection(), RequestsProjection(),
    ]

    /// The core reactions: a nod at Return, ears flat in a delete spree, landing after a carry.
    static let standardReactions: [any ReactionRule] = [EnterTapRule(), DeleteSpreeRule(), LandingRule()]
}
