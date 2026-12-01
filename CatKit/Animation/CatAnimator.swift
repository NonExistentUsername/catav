import CoreGraphics
import Foundation

/// Turns the brain's output into a `Pose` every frame, by running the catalog's animation
/// layers in order (mode pose, clips, procedural life, tail, paws; see `LayerSpec.standard`).
///
/// Each frame: layers `enter` a new mode, `receive` the brain's output, hear about paw landings,
/// then `apply` their motion to the frame. A landing while commands are handled reaches every
/// layer before this frame's `apply`; a landing during `apply` takes effect next frame.
public struct CatAnimator {
    public let layout: CatLayout
    public var geometry: KeyboardGeometry
    /// Where each mode's traits, the clips and the animation layers come from.
    public let catalog: BehaviorCatalog
    public var reduceMotion = false
    /// ⌥ is held over the cat: ears perk up in anticipation of being picked up.
    public var anticipatingGrab = false
    /// Keys currently shown pressed on the cat's keyboard.
    public private(set) var pressedKeys: [KeyCode] = []
    /// One-shot: keys a paw landed on during the last `step`.
    public private(set) var landedKeys: [KeyCode] = []
    public private(set) var pose: Pose

    private var layers: [any AnimationLayer]
    private var ctx: AnimationContext
    private var mode: Mode = .idle
    private var resolved: ResolvedMode

    public init(layout: CatLayout = .standard, geometry: KeyboardGeometry, catalog: BehaviorCatalog = .standard) {
        self.layout = layout
        self.geometry = geometry
        self.catalog = catalog
        pose = Pose(layout: layout)
        ctx = AnimationContext(layout: layout, geometry: geometry)
        resolved = catalog.modes.resolved(.idle)
        layers = catalog.layers.map { $0.make(layout, catalog) }
        for i in layers.indices { layers[i].enter(resolved, from: resolved, &ctx) }
    }

    public mutating func step(_ out: BrainOutput, dt: TimeInterval, now t: TimeInterval) -> Pose {
        ctx.now = t
        ctx.dt = CGFloat(min(max(dt, 0), 0.1))
        ctx.reduceMotion = reduceMotion
        ctx.anticipatingGrab = anticipatingGrab
        ctx.geometry = geometry

        if out.mode != mode {
            let previous = resolved
            mode = out.mode
            resolved = catalog.modes.resolved(mode)
            ctx.modeSince = t
            for i in layers.indices { layers[i].enter(resolved, from: previous, &ctx) }
        }
        ctx.inZone = out.inZone

        for i in layers.indices { layers[i].receive(out, &ctx) }
        deliverLandings()
        deliverClipEvents()
        var frame = AnimationFrame(pose: Pose(layout: layout))
        for i in layers.indices { layers[i].apply(&frame, &ctx) }
        deliverLandings()
        deliverClipEvents()

        pose = frame.pose
        pressedKeys = frame.pressedKeys
        landedKeys = frame.landedKeys
        return pose
    }

    /// Tells every layer about the clip starts, markers and ends since the last delivery.
    private mutating func deliverClipEvents() {
        let events = ctx.clipEvents
        ctx.clipEvents = []
        for event in events {
            for i in layers.indices { layers[i].clipEvent(event, &ctx) }
        }
    }

    /// Tells every layer about the paw landings since the last delivery.
    private mutating func deliverLandings() {
        let landings = ctx.landings
        ctx.landings = []
        for landing in landings {
            for i in layers.indices { layers[i].pawLanded(landing, &ctx) }
        }
    }
}
