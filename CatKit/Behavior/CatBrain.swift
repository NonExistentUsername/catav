import CoreGraphics
import Foundation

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

    public var config: BrainConfig {
        get { facts.config }
        set { facts.config = newValue }
    }
    public private(set) var mood: CatMood = .idle
    /// The states and transitions this brain runs.
    public let tree: CatBehaviorTree

    private var facts: BrainFacts
    private var planner: PawPlanner
    private var metrics = TypingMetrics()
    private var stroke = StrokeDetector()
    private var scheduler: IdleScheduler
    private var forced: IdleAction?

    private var pendingReactions: [Reaction] = []
    private var pendingCommands: [PawCommand] = []
    private var pressedBy: [KeyCode: Paw] = [:]

    public init(geometry: KeyboardGeometry, config: BrainConfig, seed: UInt64, start: TimeInterval,
                tree: CatBehaviorTree = .standard) {
        self.tree = tree
        facts = BrainFacts(config: config, start: start)
        planner = PawPlanner(geometry: geometry)
        scheduler = IdleScheduler(seed: seed)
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
        guard let p = canvasPoint else { facts.lastPointer = nil; stroke.reset(); return }
        if let last = facts.lastPointer, last.distance(to: p) > 1 { facts.lastInputAt = max(facts.lastInputAt, t) }
        facts.lastPointer = p
        if stroke.add(point: p, overCat: overCat, at: t) {
            facts.pettingUntil = t + Self.pettingLinger
            facts.lastStrokeAt = t
            facts.lastInputAt = max(facts.lastInputAt, t)
        }
    }

    public func activity(secondsSinceAnyInput: TimeInterval, secondsSinceKeyboard: TimeInterval, at t: TimeInterval) {
        facts.lastInputAt = max(facts.lastInputAt, t - secondsSinceAnyInput)
        facts.lastKeyboardAt = max(facts.lastKeyboardAt, t - secondsSinceKeyboard)
    }

    public func secureInput(_ on: Bool) {
        if on, !facts.secureOn { releaseAllHolds() }
        facts.secureOn = on
    }
    public func setBedtime(_ on: Bool) { facts.bedtime = on }

    public func napNow() { napNow(at: facts.now) }

    /// Sleep now and stay asleep until a key press or a stroke — mouse movement doesn't wake
    /// a cat that was asked to nap (the click that asked would otherwise wake it at once).
    public func napNow(at t: TimeInterval) {
        facts.napAt = max(t, facts.now)
        facts.idle.actionUntil = -.infinity
    }

    /// Releases held modifiers that the system says are no longer down (lost key-ups).
    public func reconcile(modifiers: ModifierSet) { reconcile(modifiers: modifiers, except: nil) }

    /// Drops queued paw commands and releases every hold (used when the view pauses or hides).
    public func resetTransientInput() {
        pendingCommands.removeAll()
        releaseAllHolds()
    }

    public func dragBegan() { facts.dragged = true; facts.lastInputAt = max(facts.lastInputAt, facts.now) }

    public func dragEnded() {
        guard facts.dragged else { return }
        facts.dragged = false
        facts.lastInputAt = max(facts.lastInputAt, facts.now)
        pendingReactions.append(.landing)
    }

    public func force(_ action: IdleAction) {
        forced = action
        if action != .wave { facts.lastInputAt = max(facts.lastInputAt, facts.now) }
    }

    // MARK: Tick

    public func tick(at t: TimeInterval) -> BrainOutput {
        facts.now = max(facts.now, t)
        let previous = mood
        var next = tree.select(current: mood, facts: &facts, at: t)

        if previous == .asleep, next != .asleep {
            let since = facts.asleepSince ?? t
            pendingReactions.insert(facts.lastKeyAt > since || facts.lastKeyboardAt > since ? .startle : .gentleWake, at: 0)
            facts.asleepSince = nil
            facts.idle.nextActionAt = t + scheduler.interval(bedtime: facts.bedtime)
        }
        if next == .asleep, previous != .asleep {
            facts.asleepSince = t
            facts.idle.actionUntil = -.infinity
            releaseAllHolds()
        }
        if next == .typing || next == .coveringEyes || next == .dragged { facts.idle.actionUntil = -.infinity }

        var started: IdleAction?
        if let f = forced {
            forced = nil
            if next == .asleep && f != .wave { next = .idle; facts.asleepSince = nil }
            started = f
            facts.idle.actionUntil = t + f.duration
            facts.idle.nextActionAt = facts.idle.actionUntil + scheduler.interval(bedtime: facts.bedtime)
        } else if next == .idle || next == .drowsy {
            if t >= facts.idle.actionUntil, t >= facts.idle.nextActionAt {
                let a = scheduler.next(sleepy: next == .drowsy || facts.bedtime)
                started = a
                facts.idle.actionUntil = t + a.duration
                facts.idle.nextActionAt = facts.idle.actionUntil + scheduler.interval(bedtime: facts.bedtime)
            }
        } else if next != .petting {
            // Not idle: push the next idle action out so we don't fire a backlog later.
            facts.idle.nextActionAt = max(facts.idle.nextActionAt, t + 4)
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

    private func noteKey(at t: TimeInterval, event: KeyEvent) {
        facts.breaks.noteKey(at: t, lastKeyAt: facts.lastKeyAt)
        facts.lastKeyAt = max(facts.lastKeyAt, t)
        facts.lastInputAt = max(facts.lastInputAt, t)
        facts.lastKeyboardAt = max(facts.lastKeyboardAt, t)
        metrics.record(event)
        if event.kind == .down, !event.isRepeat, event.code == .return || event.code == .keypadEnter,
           config.reactionsEnabled {
            pendingReactions.append(.enterTap)
        }
    }

    private func press(_ code: KeyCode) {
        guard !config.mirroringPaused, let a = planner.keyDown(code) else { return }
        pressedBy[a.code] = a.paw
        facts.lastGazeTarget = a.target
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
        case .typing: facts.lastGazeTarget.map(Gaze.keyboard) ?? .none
        case .petting, .breakNudge: .user
        case .idle, .drowsy: facts.lastPointer.map(Gaze.pointer) ?? .none
        case .asleep, .coveringEyes, .dragged: .none
        default: facts.lastPointer.map(Gaze.pointer) ?? .none
        }
    }
}
