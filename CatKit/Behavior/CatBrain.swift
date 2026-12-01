import CoreGraphics
import Foundation

public enum CatMood: Sendable, Equatable {
    case typing, idle, drowsy, asleep, petting, coveringEyes, breakNudge, dragged
}

public enum Reaction: Sendable, Equatable {
    case startle, gentleWake, enterTap, earsFlat, landing
}

public enum PawCommand: Sendable, Equatable {
    /// `target` is in keyboard units (u).
    case press(Paw, target: CGPoint, hold: Bool, isReturn: Bool, code: KeyCode)
    case release(Paw, code: KeyCode)
}

public enum Gaze: Sendable, Equatable {
    /// A point on the keyboard, in keyboard units.
    case keyboard(CGPoint)
    /// The mouse pointer, in canvas units.
    case pointer(CGPoint)
    /// Looking straight out of the screen at the person.
    case user
    case none
}

public struct BrainConfig: Sendable, Equatable {
    public var sleepDelay: TimeInterval = 120
    public var reactionsEnabled = true
    /// Continuous typing before a break nudge; `nil` = off.
    public var breakReminder: TimeInterval?
    public var mirroringPaused = false
    public init() {}
}

public struct BrainOutput: Sendable, Equatable {
    public var mood: CatMood
    /// One-shot: set on the tick an idle action starts.
    public var startedAction: IdleAction?
    /// One-shot reactions.
    public var reactions: [Reaction]
    /// One-shot paw commands, in the order the keys arrived.
    public var pawCommands: [PawCommand]
    public var gaze: Gaze
    public var inZone: Bool
    public var purring: Bool
}

/// The cat's behavior: turns input and time into a mood and one-shot events.
/// Pure logic with explicit time, so it can be tested with a fake clock.
public final class CatBrain {
    public static let typingWindow: TimeInterval = 1.5
    public static let coverWindow: TimeInterval = 3
    public static let breakGap: TimeInterval = 120
    public static let breakEndPause: TimeInterval = 60
    public static let breakNudgeLength: TimeInterval = 30
    public static let pettingLinger: TimeInterval = 1.2
    /// Backstop so a brain that isn't being ticked can't grow without bound.
    public static let maxPendingCommands = 64

    public var config: BrainConfig
    public private(set) var mood: CatMood = .idle

    private var planner: PawPlanner
    private var metrics = TypingMetrics()
    private var stroke = StrokeDetector()
    private var scheduler: IdleScheduler

    private var now: TimeInterval
    private var lastKeyAt: TimeInterval
    private var lastInputAt: TimeInterval
    private var lastKeyboardAt: TimeInterval = -.infinity
    private var asleepSince: TimeInterval?
    private var napAt: TimeInterval?
    private var secureOn = false
    private var bedtime = false
    private var dragged = false
    private var pettingUntil: TimeInterval = -.infinity
    private var lastStrokeAt: TimeInterval = -.infinity
    private var lastPointer: CGPoint?
    private var lastGazeTarget: CGPoint?

    private var actionUntil: TimeInterval = -.infinity
    private var nextActionAt: TimeInterval
    private var forced: IdleAction?

    private var sessionStart: TimeInterval?
    private var nudgeStart: TimeInterval?
    private var nudgedThisSession = false

    private var pendingReactions: [Reaction] = []
    private var pendingCommands: [PawCommand] = []
    private var pressedBy: [KeyCode: Paw] = [:]

    public init(geometry: KeyboardGeometry, config: BrainConfig, seed: UInt64, start: TimeInterval) {
        self.config = config
        planner = PawPlanner(geometry: geometry)
        scheduler = IdleScheduler(seed: seed)
        now = start
        lastKeyAt = -.infinity
        lastInputAt = start
        nextActionAt = start + 4
    }

    public var geometry: KeyboardGeometry {
        get { planner.geometry }
        set { planner = PawPlanner(geometry: newValue); pressedBy.removeAll() }
    }

    // MARK: Inputs

    public func key(_ e: KeyEvent) {
        let t = e.time
        reconcile(modifiers: e.modifiers, except: e.code)
        switch e.kind {
        case .down:
            noteKey(at: t, event: e)
            press(e.code)
        case .flagsChanged(let isDown):
            if e.code == .capsLock {
                noteKey(at: t, event: e)
                press(e.code)
                release(e.code)
            } else if isDown {
                noteKey(at: t, event: e)
                press(e.code)
            } else {
                release(e.code)
            }
        case .up:
            release(e.code)
        }
    }

    public func pointer(canvasPoint: CGPoint?, overCat: Bool, at t: TimeInterval) {
        guard let p = canvasPoint else { lastPointer = nil; stroke.reset(); return }
        if let last = lastPointer, last.distance(to: p) > 1 { lastInputAt = max(lastInputAt, t) }
        lastPointer = p
        if stroke.add(point: p, overCat: overCat, at: t) {
            pettingUntil = t + Self.pettingLinger
            lastStrokeAt = t
            lastInputAt = max(lastInputAt, t)
        }
    }

    public func activity(secondsSinceAnyInput: TimeInterval, secondsSinceKeyboard: TimeInterval, at t: TimeInterval) {
        lastInputAt = max(lastInputAt, t - secondsSinceAnyInput)
        lastKeyboardAt = max(lastKeyboardAt, t - secondsSinceKeyboard)
    }

    public func secureInput(_ on: Bool) {
        if on, !secureOn { releaseAllHolds() }
        secureOn = on
    }
    public func setBedtime(_ on: Bool) { bedtime = on }

    public func napNow() { napNow(at: now) }

    /// Sleep now and stay asleep until a key press or a stroke — mouse movement doesn't wake
    /// a cat that was asked to nap (the click that asked would otherwise wake it at once).
    public func napNow(at t: TimeInterval) {
        napAt = max(t, now)
        actionUntil = -.infinity
    }

    /// Releases held modifiers that the system says are no longer down (lost key-ups).
    public func reconcile(modifiers: ModifierSet) { reconcile(modifiers: modifiers, except: nil) }

    /// Drops queued paw commands and releases every hold (used when the view pauses or hides).
    public func resetTransientInput() {
        pendingCommands.removeAll()
        releaseAllHolds()
    }

    public func dragBegan() { dragged = true; lastInputAt = max(lastInputAt, now) }

    public func dragEnded() {
        guard dragged else { return }
        dragged = false
        lastInputAt = max(lastInputAt, now)
        pendingReactions.append(.landing)
    }

    public func force(_ action: IdleAction) {
        forced = action
        if action != .wave { lastInputAt = max(lastInputAt, now) }
    }

    // MARK: Tick

    public func tick(at t: TimeInterval) -> BrainOutput {
        now = max(now, t)
        let previous = mood
        var next = computeMood(at: t)

        if previous == .asleep, next != .asleep {
            let since = asleepSince ?? t
            pendingReactions.insert(lastKeyAt > since || lastKeyboardAt > since ? .startle : .gentleWake, at: 0)
            asleepSince = nil
            nextActionAt = t + scheduler.interval(bedtime: bedtime)
        }
        if next == .asleep, previous != .asleep {
            asleepSince = t
            actionUntil = -.infinity
            releaseAllHolds()
        }
        if next == .typing || next == .coveringEyes || next == .dragged { actionUntil = -.infinity }

        var started: IdleAction?
        if let f = forced {
            forced = nil
            if next == .asleep && f != .wave { next = .idle; asleepSince = nil }
            started = f
            actionUntil = t + f.duration
            nextActionAt = actionUntil + scheduler.interval(bedtime: bedtime)
        } else if next == .idle || next == .drowsy {
            if t >= actionUntil, t >= nextActionAt {
                let a = scheduler.next(sleepy: next == .drowsy || bedtime)
                started = a
                actionUntil = t + a.duration
                nextActionAt = actionUntil + scheduler.interval(bedtime: bedtime)
            }
        } else if next != .petting {
            // Not idle: push the next idle action out so we don't fire a backlog later.
            nextActionAt = max(nextActionAt, t + 4)
        }

        mood = next
        let inZone = config.reactionsEnabled && metrics.inZone(at: t)
        if config.reactionsEnabled, metrics.deleteSpree(at: t) { pendingReactions.append(.earsFlat) }

        let out = BrainOutput(
            mood: next,
            startedAction: started,
            reactions: pendingReactions,
            pawCommands: pendingCommands,
            gaze: gaze(for: next),
            inZone: inZone && next == .typing,
            purring: next == .petting
        )
        pendingReactions.removeAll()
        pendingCommands.removeAll()
        return out
    }

    // MARK: Internals

    private func computeMood(at t: TimeInterval) -> CatMood {
        if dragged { return .dragged }
        let delayScale = bedtime ? 0.5 : 1
        let sleepAt = config.sleepDelay * delayScale
        let drowsyAt = min(60, config.sleepDelay / 2) * delayScale
        let idleFor = t - lastInputAt
        let napping = napAt.map { lastKeyAt <= $0 && lastStrokeAt <= $0 && lastKeyboardAt <= $0 } ?? false
        if !napping { napAt = nil }
        let asleep = napping || idleFor >= sleepAt

        if mood == .asleep, asleep { return .asleep }
        if secureOn, t - lastKeyboardAt < Self.coverWindow { return .coveringEyes }
        if t < pettingUntil { return .petting }
        if updateBreak(at: t) { return .breakNudge }
        if t - lastKeyAt < Self.typingWindow { return .typing }
        if asleep { return .asleep }
        if idleFor >= drowsyAt { return .drowsy }
        return .idle
    }

    private func updateBreak(at t: TimeInterval) -> Bool {
        guard let limit = config.breakReminder else { nudgeStart = nil; return false }
        if let start = nudgeStart {
            if t - start >= Self.breakNudgeLength || t - lastKeyAt >= Self.breakEndPause {
                nudgeStart = nil
                sessionStart = nil
                nudgedThisSession = false
                return false
            }
            return true
        }
        if let s = sessionStart, !nudgedThisSession, t - s >= limit, t - lastKeyAt < Self.breakGap {
            nudgeStart = t
            nudgedThisSession = true
            return true
        }
        return false
    }

    private func noteKey(at t: TimeInterval, event: KeyEvent) {
        if sessionStart == nil || t - lastKeyAt >= Self.breakGap {
            sessionStart = t
            nudgedThisSession = false
        }
        lastKeyAt = max(lastKeyAt, t)
        lastInputAt = max(lastInputAt, t)
        lastKeyboardAt = max(lastKeyboardAt, t)
        metrics.record(event)
        if event.kind == .down, !event.isRepeat, event.code == .return || event.code == .keypadEnter,
           config.reactionsEnabled {
            pendingReactions.append(.enterTap)
        }
    }

    private func press(_ code: KeyCode) {
        guard !config.mirroringPaused, let a = planner.keyDown(code) else { return }
        pressedBy[a.code] = a.paw
        lastGazeTarget = a.target
        enqueue(.press(a.paw, target: a.target, hold: a.hold, isReturn: a.isReturn, code: a.code))
    }

    private func enqueue(_ c: PawCommand) {
        pendingCommands.append(c)
        if pendingCommands.count > Self.maxPendingCommands {
            pendingCommands.removeFirst(pendingCommands.count - Self.maxPendingCommands)
        }
    }

    private func releaseAllHolds() {
        for (paw, code) in planner.held {
            enqueue(.release(paw, code: code))
            pressedBy[code] = nil
        }
        planner.releaseAll()
    }

    private func reconcile(modifiers: ModifierSet, except code: KeyCode?) {
        for (paw, held) in planner.held where held != code {
            guard let cap = planner.geometry.cap(for: held), case .modifier(let kind, _) = cap.role else { continue }
            let flag: ModifierSet? = switch kind {
            case .shift: .shift
            case .control: .control
            case .option: .option
            case .command: .command
            case .function: .function
            case .capsLock: nil
            }
            if let flag, !modifiers.contains(flag) {
                _ = planner.keyUp(held)
                pressedBy[held] = nil
                enqueue(.release(paw, code: held))
            }
        }
    }

    private func release(_ code: KeyCode) {
        let canonical = planner.geometry.cap(for: code)?.code ?? code
        let heldPaw = planner.keyUp(code)
        guard let paw = heldPaw ?? pressedBy[canonical] else { return }
        pressedBy[canonical] = nil
        enqueue(.release(paw, code: canonical))
    }

    private func gaze(for mood: CatMood) -> Gaze {
        switch mood {
        case .typing: lastGazeTarget.map(Gaze.keyboard) ?? .none
        case .petting, .breakNudge: .user
        case .idle, .drowsy: lastPointer.map(Gaze.pointer) ?? .none
        case .asleep, .coveringEyes, .dragged: .none
        }
    }
}
