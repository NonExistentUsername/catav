import CoreGraphics
import Foundation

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
    /// The module switches and option values; empty = everything at its default.
    public var modules = ModuleSettings()
    public var mirroringPaused = false
    public init() {}

    /// Sleep › "Fall asleep after".
    public var sleepDelay: TimeInterval {
        get { modules[SleepModule.fallAsleepAfter] }
        set { modules[SleepModule.fallAsleepAfter] = newValue }
    }

    /// The Reactions switch.
    public var reactionsEnabled: Bool {
        get { modules.isOn(ReactionsModule()) }
        set { modules.set(.reactions, on: newValue) }
    }

    /// Continuous typing before a break nudge; `nil` = off. The Break reminders switch and its "Every".
    public var breakReminder: TimeInterval? {
        get { modules.isOn(BreakRemindersModule()) ? modules[BreakRemindersModule.every] : nil }
        set {
            modules.set(.breakReminders, on: newValue != nil)
            if let newValue { modules[BreakRemindersModule.every] = newValue }
        }
    }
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
    /// What the brain decided this tick, and why; empty unless tracing.
    public var decisions: [Decision] = []
    /// Objects beside the cat this tick (from the catalog's props).
    public var props: [PropState] = []
}

/// The cat's behavior: turns stimuli and time into a mode and one-shot events.
/// Pure logic with explicit time, so it can be tested with a fake clock. Orchestration only: key
/// mirroring, activities, projections and reaction rules each do their own part.
public final class CatBrain {
    public static let typingWindow: TimeInterval = 1.5
    public static let coverWindow: TimeInterval = 3
    public static let breakGap: TimeInterval = 120
    public static let breakEndPause: TimeInterval = 60
    public static let breakNudgeLength: TimeInterval = 30
    public static let pettingLinger: TimeInterval = 1.2
    /// Backstop, like the key mirror's: a brain that isn't being ticked keeps only the newest gestures.
    static let maxPendingGestures = KeyMirror.maxPendingCommands

    public var config: BrainConfig {
        get { facts.config }
        set {
            facts.config = newValue
            applySwitches()
        }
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
    /// The switchable modules that are off: their transitions are skipped (set with the config).
    private var off: Set<ModuleID> = []
    /// The catalog's reaction rules of modules that are on, asked in order.
    private var reactions: [any ReactionRule] = []
    /// The catalog's props of modules that are on, asked in order (no allocation on a tick when none is shown).
    private var props: [any Prop] = []
    private var keyMirror: KeyMirror
    private var activityEngine: ActivityEngine
    private var pendingGestures: [Gesture] = []
    private var pendingDecisions: [Decision] = []
    /// Records each tick's decisions in `BrainOutput.decisions` ("why did the cat do that?").
    public var tracing = false

    public init(geometry: KeyboardGeometry, config: BrainConfig, seed: UInt64, start: TimeInterval,
                catalog: BehaviorCatalog = .standard) {
        self.catalog = catalog
        state = Strategies(catalog.modes.resolved(.idle))
        facts = BrainFacts(config: config, start: start)
        facts.seed = seed
        projections = catalog.projections
        keyMirror = KeyMirror(geometry: geometry)
        activityEngine = ActivityEngine(seed: seed, activities: catalog.activities)
        applySwitches()
    }

    /// Switches filter what starts, never what's in progress: an off module's moods aren't entered
    /// (a cat in one leaves), its activities aren't picked, its rules are silent and its props go.
    /// Its projections keep running, so turning it back on resumes where it was.
    private func applySwitches() {
        off = Set(catalog.modules.filter { $0.switchable && !config.modules.isOn($0) }.map(\.id))
        reactions = zip(catalog.reactions, catalog.owners.reactions).filter { !off.contains($1) }.map(\.0)
        props = zip(catalog.props, catalog.owners.props).filter { !off.contains($1) }.map(\.0)
        activityEngine.excluded = Set(catalog.activities.filter { off.contains(catalog.owner(of: $0)) })
    }

    public var geometry: KeyboardGeometry {
        get { keyMirror.geometry }
        set { keyMirror.geometry = newValue }
    }

    // MARK: Inputs

    /// The one door in. Reaction rules, key mirroring and the activity engine see the stimulus first,
    /// against the facts as they were (a landing needs a drag in progress; Secure Input releases holds
    /// only as it turns on); then each projection updates the facts, in catalog order.
    public func receive(_ stimulus: any Stimulus, at t: TimeInterval) {
        for rule in reactions { if let g = rule.react(to: stimulus, facts, at: t) { offer(g, by: rule, at: t) } }
        keyMirror.receive(stimulus, &facts)
        activityEngine.receive(stimulus)
        for i in projections.indices { projections[i].receive(stimulus, &facts, at: t) }
    }

    // MARK: Tick

    public func tick(at t: TimeInterval) -> BrainOutput {
        facts.now = max(facts.now, t)
        for i in projections.indices { projections[i].tick(&facts, at: t) }
        // A switched-off module can't call the cat up, whatever its projection (still running) left.
        if !off.isEmpty, !facts.wakeCalls.isEmpty { facts.wakeCalls.subtract(off) }
        let winner = catalog.modes.winningTransition(current: mode, facts: facts, at: t, off: off)
        var next = winner?.to ?? mode
        if next != mode, let winner {
            note(.modeChanged(from: mode, to: next, priority: winner.priority, condition: winner.when.name))
            perform(state.lifecycle.willExit(to: next, &facts, at: t), at: t)
            state = Strategies(catalog.modes.resolved(next))
            perform(state.lifecycle.didEnter(from: mode, &facts, at: t), at: t)
        }
        if state.activities.cancelsCurrentActivity { facts.activity.activityUntil = -.infinity }

        let (redirected, started, requested) = activityEngine.tick(state.lifecycle, state.activities, &facts, at: t)
        if let redirected, let started {
            note(.redirected(to: redirected, by: started))
            next = redirected
            state = Strategies(catalog.modes.resolved(next))
        }
        if let started {
            note(.activityStarted(started, requested: requested))
            receive(ActivityStarted(activity: started), at: t)
        }

        mode = next
        let inZone = config.reactionsEnabled && facts.metrics.inZone(at: t)
        for rule in reactions { if let g = rule.tick(facts, at: t) { offer(g, by: rule, at: t) } }

        defer { pendingGestures.removeAll(); pendingDecisions.removeAll() }
        return BrainOutput(mode: next, startedActivity: started, gestures: pendingGestures,
                           pawCommands: keyMirror.drain(), gaze: state.gaze.gaze(facts),
                           inZone: inZone && state.showsFocus, purring: state.purrs, decisions: pendingDecisions,
                           props: props.compactMap { p in
                               p.state(facts, at: t).map { PropState(id: p.id, fill: $0, variant: p.variant(facts, at: t)) }
                           })
    }

    /// A rule's gesture: played if admitted, otherwise held back (and traced either way).
    private func offer(_ g: Gesture, by rule: any ReactionRule, at t: TimeInterval) {
        if let reason = holdReason(g, at: t) {
            note(.gestureHeldBack(g, by: Self.name(of: rule), reason: reason))
        } else {
            note(.gesturePlayed(g, by: Self.name(of: rule)))
            queue(g)
        }
    }

    /// Records a decision; the autoclosure keeps tracing free when it's off.
    private func note(_ decision: @autoclosure () -> Decision) {
        if tracing { pendingDecisions.append(decision()) }
    }

    private static func name(of value: Any) -> String { String(describing: type(of: value)) }

    /// Ambient reactions wait while the person types and spend from the attention budget.
    private func holdReason(_ g: Gesture, at t: TimeInterval) -> HoldReason? {
        guard g.priority < .ambient + 50 else { return nil }   // the whole ambient band (±50) and below
        if t - facts.lastKeyAt < Self.typingWindow { return .typing }
        return facts.attention.spend(at: t) ? nil : .budget
    }

    private func queue(_ g: Gesture) {
        pendingGestures.append(g)
        if pendingGestures.count > Self.maxPendingGestures {
            pendingGestures.removeFirst(pendingGestures.count - Self.maxPendingGestures)
        }
    }

    private func perform(_ effects: [BrainEffect], at t: TimeInterval) {
        for effect in effects {
            switch effect {
            case .gestureFirst(let r):
                note(.gesturePlayed(r, by: "lifecycle"))
                pendingGestures.insert(r, at: 0)
            case .cancelCurrentActivity: facts.activity.activityUntil = -.infinity
            case .releaseAllHolds: keyMirror.releaseAllHolds()
            case .rescheduleActivities: facts.activity.nextActivityAt = t + activityEngine.interval(bedtime: facts.bedtime)
            }
        }
    }
}
