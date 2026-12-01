import CoreGraphics
import Foundation

/// What a paw does for a key, queued by the key mirror and handed out each tick.
public enum PawCommand: Sendable, Equatable {
    /// `target` is in keyboard units (u).
    case press(Paw, target: CGPoint, hold: Bool, isReturn: Bool, code: KeyCode)
    case release(Paw, code: KeyCode)
}

/// Mirrors keys onto the paws: which paw presses each key, which keys are held, and the paw
/// commands queued for the next tick.
struct KeyMirror: Sendable {
    /// Backstop so a brain that isn't being ticked can't grow without bound.
    static let maxPendingCommands = 64

    private var planner: PawPlanner
    private var pendingCommands: [PawCommand] = []
    private var pressedBy: [KeyCode: Paw] = [:]

    init(geometry: KeyboardGeometry) { planner = PawPlanner(geometry: geometry) }

    var geometry: KeyboardGeometry {
        get { planner.geometry }
        set { planner = PawPlanner(geometry: newValue); pressedBy.removeAll() }
    }

    /// Sees the facts as they were (Secure Input releases holds only as it turns on); a press
    /// sets `lastGazeTarget`.
    mutating func receive(_ stimulus: any Stimulus, _ facts: inout BrainFacts) {
        switch stimulus {
        case let key as KeyInput:
            mirror(key, &facts)
        case let reported as ModifiersReported:
            reconcile(modifiers: reported.modifiers, except: nil)
        case is TransientInputReset:
            pendingCommands.removeAll()
            releaseAllHolds()
        case let secure as SecureInputChanged:
            if secure.on, !facts.secureOn { releaseAllHolds() }
        default:
            break
        }
    }

    /// The commands queued since the last drain, in the order the keys arrived.
    mutating func drain() -> [PawCommand] {
        let out = pendingCommands
        pendingCommands.removeAll()
        return out
    }

    mutating func releaseAllHolds() {
        for (paw, code) in planner.held {
            enqueue(.release(paw, code: code))
            pressedBy[code] = nil
        }
        planner.releaseAll()
    }

    /// Paw commands for a key: first releases held modifiers its flags say are up.
    private mutating func mirror(_ key: KeyInput, _ facts: inout BrainFacts) {
        reconcile(modifiers: key.modifiers, except: key.code)
        switch key.kind {
        case .down:
            press(key.code, &facts)
        case .flagsChanged(let isDown):
            if key.code == .capsLock {
                press(key.code, &facts)
                release(key.code)
            } else if isDown {
                press(key.code, &facts)
            } else {
                release(key.code)
            }
        case .up:
            release(key.code)
        }
    }

    private mutating func press(_ code: KeyCode, _ facts: inout BrainFacts) {
        guard !facts.config.mirroringPaused, let a = planner.keyDown(code) else { return }
        pressedBy[a.code] = a.paw
        facts.lastGazeTarget = a.target
        enqueue(.press(a.paw, target: a.target, hold: a.hold, isReturn: a.isReturn, code: a.code))
    }

    private mutating func enqueue(_ c: PawCommand) {
        pendingCommands.append(c)
        if pendingCommands.count > Self.maxPendingCommands {
            pendingCommands.removeFirst(pendingCommands.count - Self.maxPendingCommands)
        }
    }

    private mutating func reconcile(modifiers: ModifierSet, except code: KeyCode?) {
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

    private mutating func release(_ code: KeyCode) {
        let canonical = planner.geometry.cap(for: code)?.code ?? code
        let heldPaw = planner.keyUp(code)
        guard let paw = heldPaw ?? pressedBy[canonical] else { return }
        pressedBy[canonical] = nil
        enqueue(.release(paw, code: canonical))
    }
}
