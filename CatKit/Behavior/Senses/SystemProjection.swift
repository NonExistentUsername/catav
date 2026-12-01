import Foundation

/// What the system reports: idle times, Secure Input and bedtime.
public struct SystemProjection: Projection {
    public init() {}

    public func receive(_ stimulus: any Stimulus, _ facts: inout BrainFacts, at t: TimeInterval) {
        switch stimulus {
        case let report as ActivityReport:
            facts.lastInputAt = max(facts.lastInputAt, t - report.sinceAnyInput)
            facts.lastKeyboardAt = max(facts.lastKeyboardAt, t - report.sinceKeyboard)
        case let secure as SecureInputChanged:
            facts.secureOn = secure.on
        case let bedtime as BedtimeChanged:
            facts.bedtime = bedtime.on
        default:
            break
        }
    }
}
