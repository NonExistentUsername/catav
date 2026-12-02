import Foundation

/// Key presses: the last key and input times, the break session and typing metrics; each tick,
/// the break timer and whether a delete spree began.
public struct KeyboardProjection: Projection {
    public init() {}

    public func receive(_ stimulus: any Stimulus, _ facts: inout BrainFacts, at t: TimeInterval) {
        if let reported = stimulus as? ModifiersReported { facts.capsLock = reported.modifiers.contains(.capsLock) }
        guard let key = stimulus as? KeyInput else { return }
        facts.capsLock = key.modifiers.contains(.capsLock)
        switch key.kind {
        case .down: break
        case .flagsChanged(let isDown): guard isDown || key.code == .capsLock else { return }
        case .up: return
        }
        facts.breaks.noteKey(at: t, lastKeyAt: facts.lastKeyAt)
        facts.lastKeyAt = max(facts.lastKeyAt, t)
        facts.lastInputAt = max(facts.lastInputAt, t)
        facts.lastKeyboardAt = max(facts.lastKeyboardAt, t)
        facts.metrics.record(key, at: t)
    }

    public func tick(_ facts: inout BrainFacts, at t: TimeInterval) {
        _ = facts.breaks.update(at: t, lastKeyAt: facts.lastKeyAt, limit: facts.config.breakReminder)
        // With reactions off the spree latch isn't consulted at all.
        facts.deleteSpreeBegan = facts.config.reactionsEnabled && facts.metrics.deleteSpree(at: t)
    }
}
