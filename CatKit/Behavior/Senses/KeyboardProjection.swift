import Foundation

/// Key presses: the last key and input times, the break session and typing metrics; each tick,
/// the break timer.
public struct KeyboardProjection: Projection {
    public init() {}

    public func receive(_ stimulus: any Stimulus, _ facts: inout BrainFacts, at t: TimeInterval) {
        guard let key = stimulus as? KeyInput else { return }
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
    }
}
