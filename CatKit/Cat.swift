import Foundation

/// What one frame of the cat produced.
public struct CatFrame: Sendable {
    public let output: BrainOutput
    public let pose: Pose
    public let pressedKeys: [KeyCode]
    public let landedKeys: [KeyCode]
}

/// The cat: a brain that decides and an animator that moves, wired together once.
/// The view, the tests and the golden runner all hold one of these.
public final class Cat {
    public let brain: CatBrain
    private var animator: CatAnimator

    public init(layout: CatLayout = .standard, geometry: KeyboardGeometry, config: BrainConfig, seed: UInt64,
                start: TimeInterval, catalog: BehaviorCatalog = .standard) {
        brain = CatBrain(geometry: geometry, config: config, seed: seed, start: start, catalog: catalog)
        animator = CatAnimator(layout: layout, geometry: geometry, catalog: catalog)
    }

    public var geometry: KeyboardGeometry {
        get { brain.geometry }
        set {
            brain.geometry = newValue
            animator.geometry = newValue
        }
    }
    public var reduceMotion: Bool {
        get { animator.reduceMotion }
        set { animator.reduceMotion = newValue }
    }
    public var anticipatingGrab: Bool {
        get { animator.anticipatingGrab }
        set { animator.anticipatingGrab = newValue }
    }

    public func receive(_ stimulus: any Stimulus, at t: TimeInterval) { brain.receive(stimulus, at: t) }

    /// Records why the cat does what it does, in each frame's `output.decisions`.
    public var tracing: Bool {
        get { brain.tracing }
        set { brain.tracing = newValue }
    }

    /// Ticks the brain at `now`, then moves the animator by `dt`.
    public func step(dt: TimeInterval, now: TimeInterval) -> CatFrame {
        let out = brain.tick(at: now)
        let pose = animator.step(out, dt: dt, now: now)
        return CatFrame(output: out, pose: pose, pressedKeys: animator.pressedKeys, landedKeys: animator.landedKeys)
    }
}
