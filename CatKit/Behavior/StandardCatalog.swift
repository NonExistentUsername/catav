import Foundation

public extension BehaviorCatalog {
    /// The cat as it ships.
    static let standard = BehaviorCatalog(
        modes: .standard,
        activities: [.lookAround, .earTwitch, .groom, .stretch, .yawn, .tailCurl, .sitShift, .slowBlink, .wave],
        clips: [
            .lookAround, .earTwitch, .groom, .stretch, .yawn, .tailCurl, .sitShift, .slowBlink, .wave,
            .startle, .gentleWake, .enterTap, .earsFlat, .landing,
            .settleToSleep, .knead, .bigStretch,
        ],
        layers: LayerSpec.standard,
        projections: standardProjections)

    /// The core senses: keyboard, pointer, system (idle times, Secure Input, bedtime) and requests
    /// (nap, drag, a requested activity).
    static let standardProjections: [any Projection] = [
        KeyboardProjection(), PointerProjection(), SystemProjection(), RequestsProjection(),
    ]
}
