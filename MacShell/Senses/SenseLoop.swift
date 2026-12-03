import Foundation

/// A sensor the app polls for the cat, declared once: when the cat wants it, how often to read it,
/// what to send on a change, and what (if anything) to send when it stops being wanted. The
/// readers themselves live in the app; `SenseLoop` decides when to call them.
public struct PolledSense<Reading: Equatable> {
    /// Loop ticks between reads while wanted.
    public let every: Int
    /// Whether the cat wants this sense now, from the options and whether the cat is on screen.
    public let wanted: @MainActor (ModuleSettings, Bool) -> Bool
    public let read: @MainActor () -> Reading
    /// Whether a reading is worth sending, given the last one sent (nil: none since it became wanted).
    public let changed: (Reading?, Reading) -> Bool
    public let stimulus: (Reading) -> any Stimulus
    /// Sent when the sense stops being wanted, if the last reading sent was something else.
    public let offReading: Reading?

    public init(every: Int, wanted: @escaping @MainActor (ModuleSettings, Bool) -> Bool,
                read: @escaping @MainActor () -> Reading, changed: @escaping (Reading?, Reading) -> Bool = { $0 != $1 },
                stimulus: @escaping (Reading) -> any Stimulus, offReading: Reading? = nil) {
        self.every = every
        self.wanted = wanted
        self.read = read
        self.changed = changed
        self.stimulus = stimulus
        self.offReading = offReading
    }
}

/// Runs the app's polled senses: each is read only while wanted (every `every` ticks, and at once
/// when it becomes wanted), only changes reach the cat, and a sense that stops being wanted sends
/// its off reading (if it has one) and forgets its last, so the next read always reports.
@MainActor
public final class SenseLoop {
    private let send: (any Stimulus) -> Void
    private var senses: [(ModuleSettings, Bool) -> Void] = []

    public init(send: @escaping (any Stimulus) -> Void) { self.send = send }

    public func add<R: Equatable>(_ sense: PolledSense<R>) {
        var last: R?
        var wasWanted = false
        var sinceRead = 0
        let send = self.send
        senses.append { settings, onScreen in
            let wanted = sense.wanted(settings, onScreen)
            defer { wasWanted = wanted }
            guard wanted else {
                if wasWanted, let off = sense.offReading, last.map({ $0 != off }) ?? false { send(sense.stimulus(off)) }
                last = nil
                return
            }
            sinceRead += 1
            guard !wasWanted || sinceRead >= sense.every else { return }
            sinceRead = 0
            let reading = sense.read()
            if sense.changed(last, reading) {
                last = reading
                send(sense.stimulus(reading))
            }
        }
    }

    /// One step: call every 0.5 s, and when the settings change.
    public func tick(settings: ModuleSettings, catOnScreen: Bool) {
        for sense in senses { sense(settings, catOnScreen) }
    }
}
