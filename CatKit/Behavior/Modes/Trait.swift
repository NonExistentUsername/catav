import Foundation

/// One setting of a mode (its gaze, its breathing, its frame rate, …). A mode lists the traits it
/// changes; every other trait is inherited from the nearest ancestor that sets it, else `standard`.
/// A new layer adds a type conforming to `Trait` and reads it from the resolved mode.
///
/// A trait is replaced as a whole: a child that sets `Breathing(scale: 1.5)` gets that trait's other
/// fields from their defaults, not from the parent.
///
/// In test files, write `CatKit.Trait`: Swift Testing also declares a `Trait`.
public protocol Trait: Sendable {
    /// The value when no mode in the chain sets this trait.
    static var standard: Self { get }
}

/// A set of traits, at most one per type.
public struct Traits: Sendable {
    private var stored: [ObjectIdentifier: any Trait]

    /// Later entries of the same type replace earlier ones.
    public init(_ traits: [any Trait] = []) {
        stored = [:]
        for t in traits { stored[ObjectIdentifier(type(of: t))] = t }
    }

    /// The stored value, else `T.standard`.
    public subscript<T: Trait>(_ type: T.Type) -> T {
        (stored[ObjectIdentifier(type)] as? T) ?? T.standard
    }

    /// These traits overridden, per type, by `child`'s.
    func merging(_ child: Traits) -> Traits {
        var out = self
        out.stored.merge(child.stored) { _, new in new }
        return out
    }
}
