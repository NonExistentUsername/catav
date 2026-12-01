import Foundation

/// Names an object the cat can have beside it or on it (a popcorn bucket, headphones, …).
public struct PropID: Hashable, Sendable, CustomStringConvertible {
    public let name: String
    public init(_ name: String) { self.name = name }
    public var description: String { name }
}

/// A prop the brain says is present this tick, with how full it is (0 empty … 1 full).
public struct PropState: Sendable, Equatable {
    public var id: PropID
    public var fill: Double

    public init(id: PropID, fill: Double) {
        self.id = id
        self.fill = fill
    }
}

/// Where a part of a prop is drawn. Every part is drawn in canvas coordinates as if the cat were
/// at rest; the renderer moves it with what it's attached to.
public enum PropAnchor: Sendable {
    /// Beside the cat: between its body and the keyboard (the keyboard hides what drops below its top edge).
    case scene
    /// On the head, following its tilt and offset.
    case head
    /// In a paw, above it, following it from its rest position (`CatLayout.restPawL` / `restPawR`).
    case leftPaw, rightPaw
    /// Behind the whole cat (far snowflakes).
    case backdrop
    /// In front of everything (near snowflakes, confetti).
    case foreground
    /// On top of the keyboard but under the paws (a snow drift, garlands).
    case onKeyboard
    /// On an ear, turning with it when it flicks or flattens.
    case leftEar, rightEar
}

/// An object the cat can have: when it's there (from the facts) and how it's drawn.
public protocol Prop: Sendable {
    var id: PropID { get }
    /// When it's shown, how full it is (0 empty … 1 full); nil = not shown. Pure: reads facts only.
    /// The brain reports it under `id`.
    func state(_ facts: BrainFacts, at t: TimeInterval) -> Double?
    @MainActor func makeDrawing(_ layout: CatLayout) -> any PropDrawing
}
