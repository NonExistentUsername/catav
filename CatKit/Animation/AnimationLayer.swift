import CoreGraphics
import Foundation

/// One part of the cat's motion (breathing, blinks, the tail, the paws, …). The animator calls
/// every layer of its catalog in order: `enter` when the mode changes (read the mode's traits
/// here, never per frame), `receive` with the brain's output, `pawLanded` for each paw landing,
/// `clipEvent` for each clip start, marker and end, then `apply` to add the layer's motion to the frame.
public protocol AnimationLayer: Sendable {
    mutating func enter(_ mode: ResolvedMode, from previous: ResolvedMode, _ ctx: inout AnimationContext)
    mutating func receive(_ output: BrainOutput, _ ctx: inout AnimationContext)
    mutating func pawLanded(_ landing: PawLanding, _ ctx: inout AnimationContext)
    mutating func clipEvent(_ event: ClipEvent, _ ctx: inout AnimationContext)
    mutating func apply(_ frame: inout AnimationFrame, _ ctx: inout AnimationContext)
}

public extension AnimationLayer {
    mutating func enter(_ mode: ResolvedMode, from previous: ResolvedMode, _ ctx: inout AnimationContext) {}
    mutating func receive(_ output: BrainOutput, _ ctx: inout AnimationContext) {}
    mutating func pawLanded(_ landing: PawLanding, _ ctx: inout AnimationContext) {}
    mutating func clipEvent(_ event: ClipEvent, _ ctx: inout AnimationContext) {}
    mutating func apply(_ frame: inout AnimationFrame, _ ctx: inout AnimationContext) {}
}

/// Something that happened to a playing clip. A clip cut short (cleared by a mode, or restarted)
/// ends with `cut: true`.
public enum ClipEvent: Sendable, Equatable {
    case started(ClipID)
    case marker(ClipID, String)
    case ended(ClipID, cut: Bool)
}

/// A paw came down on a key.
public struct PawLanding: Sendable, Equatable {
    public let paw: Paw
    public let code: KeyCode

    public init(paw: Paw, code: KeyCode) {
        self.paw = paw
        self.code = code
    }
}

/// What every layer may read, kept by the animator across frames. Layers treat it as read-only,
/// except that the paws layer appends to `landings`.
public struct AnimationContext: Sendable {
    public var now: TimeInterval = 0
    /// This frame's time step, clamped to 0…0.1 s.
    public var dt: CGFloat = 0
    public var layout: CatLayout
    public var geometry: KeyboardGeometry
    public var reduceMotion = false
    public var anticipatingGrab = false
    public var inZone = false
    /// When the current mode began.
    public var modeSince: TimeInterval = 0
    /// Appended by the paws layer; the animator passes them to every layer's `pawLanded`.
    public var landings: [PawLanding] = []
    /// Appended by the clip layer; the animator passes them to every layer's `clipEvent`.
    public var clipEvents: [ClipEvent] = []

    public var motion: CGFloat { reduceMotion ? 0.5 : 1 }

    public init(layout: CatLayout, geometry: KeyboardGeometry) {
        self.layout = layout
        self.geometry = geometry
    }
}

/// One value per paw, stored inline so filling it allocates nothing.
public struct PawPair<T: Sendable>: Sendable {
    public var left: T
    public var right: T

    public init(left: T, right: T) { self.left = left; self.right = right }

    public subscript(paw: Paw) -> T {
        get { paw == .left ? left : right }
        set { if paw == .left { left = newValue } else { right = newValue } }
    }
}

/// The frame being built: the pose, and what earlier layers leave for later ones.
public struct AnimationFrame: Sendable {
    public var pose: Pose
    /// Where the mode wants free paws to rest.
    public var restPaws: [Paw: CGPoint] = [:]
    /// Clips pulling paws toward a point, with a 0…1 weight.
    public var pawPulls: [Paw: (point: CGPoint, weight: CGFloat)] = [:]
    /// How much each paw's landing still bumps the body, 0…1.
    /// A paw no layer has bumped reads 0, so a catalog without the bump layer has no bump.
    public var landBump = PawPair<CGFloat>(left: 0, right: 0)
    public var pressedKeys: [KeyCode] = []
    public var landedKeys: [KeyCode] = []

    public init(pose: Pose) {
        self.pose = pose
    }
}

/// A named layer factory. Names are unique within a catalog.
public struct LayerSpec: Sendable {
    public let name: String
    public let make: @Sendable (CatLayout, BehaviorCatalog) -> any AnimationLayer

    public init(name: String, make: @escaping @Sendable (CatLayout, BehaviorCatalog) -> any AnimationLayer) {
        self.name = name
        self.make = make
    }

    /// The cat's layers, in the order they apply each frame.
    public static let standard: [LayerSpec] = [
        LayerSpec(name: "modePose") { layout, _ in ModePoseLayer(layout: layout) },
        LayerSpec(name: "clips") { _, catalog in ClipLayer(clips: catalog.clips) },
        LayerSpec(name: "breathing") { _, _ in BreathingLayer() },
        LayerSpec(name: "earFlicks") { _, _ in EarFlickLayer() },
        LayerSpec(name: "purr") { _, _ in PurrLayer() },
        LayerSpec(name: "gaze") { _, _ in GazeLayer() },
        LayerSpec(name: "landBump") { _, _ in LandBumpLayer() },
        LayerSpec(name: "blink") { _, _ in BlinkLayer() },
        LayerSpec(name: "limits") { _, _ in LimitsLayer() },
        LayerSpec(name: "posture") { _, _ in PostureLayer() },
        LayerSpec(name: "tail") { layout, _ in TailLayer(layout: layout) },
        LayerSpec(name: "zzz") { _, _ in ZzzLayer() },
        LayerSpec(name: "paws") { layout, _ in PawsLayer(layout: layout) },
        LayerSpec(name: "props") { _, _ in PropsLayer() },
    ]
}
