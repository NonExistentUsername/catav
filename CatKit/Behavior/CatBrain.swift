import CoreGraphics
import Foundation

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
    public var mode: Mode
    /// One-shot: set on the tick an activity starts.
    public var startedActivity: Activity?
    /// One-shot gestures.
    public var gestures: [Gesture]
    /// One-shot paw commands, in the order the keys arrived.
    public var pawCommands: [PawCommand]
    public var gaze: Gaze
    public var inZone: Bool
    public var purring: Bool
}

/// The cat's behavior: turns stimuli and time into a mode and one-shot events.
/// Pure logic with explicit time, so it can be tested with a fake clock.
public final class CatBrain {
    public static let typingWindow: TimeInterval = 1.5
    public static let coverWindow: TimeInterval = 3
    public static let breakGap: TimeInterval = 120
    public static let breakEndPause: TimeInterval = 60
    public static let breakNudgeLength: TimeInterval = 30
    public static let pettingLinger: TimeInterval = 1.2
    /// The gestures this brain can emit; the catalog must have their clips. (Reaction rules will
    /// register their own gestures once they exist.)
    public static let emittedGestures: [Gesture] = [.startle, .gentleWake, .enterTap, .earsFlat, .landing]
    /// Backstop so a brain that isn't being ticked can't grow without bound.
    public static let maxPendingCommands = 64

    public var config: BrainConfig {
        get { facts.config }
        set { facts.config = newValue }
    }
    public private(set) var mode: Mode = .idle
    /// The modes and transitions this brain runs.
    public let catalog: BehaviorCatalog
    /// `mode`'s strategies, looked up when the mode changes.
    private var state: Strategies

    private struct Strategies {
        let lifecycle: any ModeLifecycle
        let activities: any ActivityStrategy
        let gaze: any GazeStrategy
        let purrs: Bool
        let showsFocus: Bool

        init(_ mode: ResolvedMode) {
            lifecycle = mode[UsesLifecycle.self].strategy
            activities = mode[UsesActivities.self].strategy
            gaze = mode[UsesGaze.self].strategy
            purrs = mode[Purrs.self].on
            showsFocus = mode[ShowsFocus.self].on
        }
    }

    /// Read-only outside the brain (tests check what projections stored).
    private(set) var facts: BrainFacts
    /// The catalog's projections, with their own state (each brain keeps its own copy).
    private var projections: [any Projection]
    private var planner: PawPlanner
    private var picker: ActivityPicker
    private var forced: Activity?

    private var pendingGestures: [Gesture] = []
    private var pendingCommands: [PawCommand] = []
    private var pressedBy: [KeyCode: Paw] = [:]

    public init(geometry: KeyboardGeometry, config: BrainConfig, seed: UInt64, start: TimeInterval,
                catalog: BehaviorCatalog = .standard) {
        self.catalog = catalog
        state = Strategies(catalog.modes.resolved(.idle))
        facts = BrainFacts(config: config, start: start)
        projections = catalog.projections
        planner = PawPlanner(geometry: geometry)
        picker = ActivityPicker(seed: seed, activities: catalog.activities)
    }

    public var geometry: KeyboardGeometry {
        get { planner.geometry }
        set { planner = PawPlanner(geometry: newValue); pressedBy.removeAll() }
    }

    // MARK: Inputs

    /// The one door in. The brain's own parts see the stimulus first, against the facts as they
    /// were (a landing needs a drag in progress; Secure Input releases holds only as it turns on);
    /// then each projection updates the facts, in catalog order.
    public func receive(_ stimulus: any Stimulus, at t: TimeInterval) {
        switch stimulus {
        case let key as KeyInput:
            mirror(key)
            if key.kind == .down, !key.isRepeat, key.code == .return || key.code == .keypadEnter,
               config.reactionsEnabled {
                pendingGestures.append(.enterTap)
            }
        case let reported as ModifiersReported:
            reconcile(modifiers: reported.modifiers, except: nil)
        case is TransientInputReset:
            pendingCommands.removeAll()
            releaseAllHolds()
        case let secure as SecureInputChanged:
            if secure.on, !facts.secureOn { releaseAllHolds() }
        case is DragEnded:
            if facts.dragged { pendingGestures.append(.landing) }
        case let request as ActivityRequested:
            forced = request.activity
        default:
            break
        }
        for i in projections.indices { projections[i].receive(stimulus, &facts, at: t) }
    }

    // MARK: Tick

    public func tick(at t: TimeInterval) -> BrainOutput {
        facts.now = max(facts.now, t)
        for i in projections.indices { projections[i].tick(&facts, at: t) }
        var next = catalog.modes.select(current: mode, facts: &facts, at: t)
        if next != mode {
            perform(state.lifecycle.willExit(to: next, &facts, at: t), at: t)
            state = Strategies(catalog.modes.resolved(next))
            perform(state.lifecycle.didEnter(from: mode, &facts, at: t), at: t)
        }
        if state.activities.cancelsCurrentActivity { facts.activity.activityUntil = -.infinity }

        var started: Activity?
        if let f = forced {
            forced = nil
            if let redirected = state.lifecycle.redirect(forced: f, &facts) {
                next = redirected
                state = Strategies(catalog.modes.resolved(next))
            }
            started = f
            facts.activity.activityUntil = t + f.duration
            facts.activity.nextActivityAt = facts.activity.activityUntil + picker.interval(bedtime: facts.bedtime)
        } else {
            var clock = facts.activity
            started = state.activities.tick(&clock, picker: &picker, facts: facts, at: t)
            facts.activity = clock
        }

        mode = next
        let inZone = config.reactionsEnabled && facts.metrics.inZone(at: t)
        if config.reactionsEnabled, facts.metrics.deleteSpree(at: t) { pendingGestures.append(.earsFlat) }

        let out = BrainOutput(
            mode: next,
            startedActivity: started,
            gestures: pendingGestures,
            pawCommands: pendingCommands,
            gaze: state.gaze.gaze(facts),
            inZone: inZone && state.showsFocus,
            purring: state.purrs
        )
        pendingGestures.removeAll()
        pendingCommands.removeAll()
        return out
    }

    private func perform(_ effects: [BrainEffect], at t: TimeInterval) {
        for effect in effects {
            switch effect {
            case .gestureFirst(let r): pendingGestures.insert(r, at: 0)
            case .cancelCurrentActivity: facts.activity.activityUntil = -.infinity
            case .releaseAllHolds: releaseAllHolds()
            case .rescheduleActivities: facts.activity.nextActivityAt = t + picker.interval(bedtime: facts.bedtime)
            }
        }
    }

    // MARK: Internals

    /// Paw commands for a key: first releases held modifiers its flags say are up.
    private func mirror(_ key: KeyInput) {
        reconcile(modifiers: key.modifiers, except: key.code)
        switch key.kind {
        case .down:
            press(key.code)
        case .flagsChanged(let isDown):
            if key.code == .capsLock {
                press(key.code)
                release(key.code)
            } else if isDown {
                press(key.code)
            } else {
                release(key.code)
            }
        case .up:
            release(key.code)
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
}
