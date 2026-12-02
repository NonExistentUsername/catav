import Foundation

/// Names an object the cat can have beside it or on it (a popcorn bucket, headphones, …).
public struct PropID: Hashable, Sendable, CustomStringConvertible {
    public let name: String
    public init(_ name: String) { self.name = name }
    public var description: String { name }
}

/// A prop the brain says is present this tick, with how full it is (0 empty … 1 full) and which
/// look it shows (`Prop.variant`).
public struct PropState: Sendable, Equatable {
    public var id: PropID
    public var fill: Double
    public var variant: Int

    public init(id: PropID, fill: Double, variant: Int = 0) {
        self.id = id
        self.fill = fill
        self.variant = variant
    }
}

/// How a prop lights the cat's keyboard this frame: a backlight (0 off … 1 full: glowing legends
/// and light between the keys) and keys lit in a color (drawn like a pressed key). The renderer
/// combines every prop's: the brightest backlight, and all lit keys.
/// How a prop lights the whole scene: `night` (0 … 1) dims the cat's fur and the keyboard toward
/// black, while the eyes (which gain a glow), lit keys, the backlight and key pop-ups keep theirs.
public struct SceneLight: Sendable, Equatable {
    public var night: CGFloat
    public init(night: CGFloat) { self.night = night }
}

public struct KeyboardLighting: Sendable, Equatable {
    public var backlight: CGFloat
    public var keys: [KeyCode: RGBA]

    public init(backlight: CGFloat = 0, keys: [KeyCode: RGBA] = [:]) {
        self.backlight = backlight
        self.keys = keys
    }
}

/// What a prop's drawing is made from: the cat's layout and the keyboard it sits at. A drawing
/// is made again when the keyboard layout changes (ANSI, ISO, JIS).
public struct PropScene: Sendable {
    public let layout: CatLayout
    public let geometry: KeyboardGeometry
    /// The keyboard's outline in canvas units (its body, bezel included).
    public let keyboard: CGRect

    public init(layout: CatLayout, geometry: KeyboardGeometry) {
        self.layout = layout
        self.geometry = geometry
        keyboard = layout.keyboardBase(geometry)
    }

    /// A key's cap in canvas units, if the keyboard has it.
    public func keyRect(_ code: KeyCode) -> CGRect? {
        geometry.cap(for: code).map { layout.canvasRect(keyRect: $0.rect, geometry: geometry) }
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
    /// At the neck, moving with the body. While a neck part is shown it stands in for the theme's
    /// scarf or bow tie, which is hidden.
    case neck
}

/// An object the cat can have: when it's there (from the facts) and how it's drawn.
public protocol Prop: Sendable {
    var id: PropID { get }
    /// When it's shown, how full it is (0 empty … 1 full); nil = not shown. Pure: reads facts only.
    /// The brain reports it under `id`.
    func state(_ facts: BrainFacts, at t: TimeInterval) -> Double?
    /// Which look the drawing shows (a color set, a light mode …): the module defines the numbers.
    /// Read only while the prop is shown.
    func variant(_ facts: BrainFacts, at t: TimeInterval) -> Int
    @MainActor func makeDrawing(_ scene: PropScene) -> any PropDrawing
}

public extension Prop {
    func variant(_ facts: BrainFacts, at t: TimeInterval) -> Int { 0 }
}
