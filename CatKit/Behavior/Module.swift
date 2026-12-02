import Foundation

/// Names a behavior module (stable: it will also prefix the module's stored settings).
public struct ModuleID: Hashable, Sendable, CustomStringConvertible {
    public let name: String
    public init(_ name: String) { self.name = name }
    public var description: String { name }

    /// The cat itself; always on.
    public static let core = ModuleID("core")
}

/// One feature of the cat: its modes, activities, gestures, senses, props and layers. A module
/// registers its parts into a `CatalogBuilder`, in any order; the builder checks them all once.
public protocol BehaviorModule: Sendable {
    var id: ModuleID { get }
    var title: String { get }
    /// One line for Settings.
    var summary: String { get }
    /// Whether the person can turn it off (false only for core).
    var switchable: Bool { get }
    var enabledByDefault: Bool { get }
    /// Its options, in the order Settings shows them; their values reach the cat in `BrainConfig.modules`.
    var settings: [SettingSpec] { get }
    /// Scenes Settings can play to show the feature (a ▶ beside it), in the order shown.
    var previews: [BehaviorPreview] { get }
    func register(into catalog: inout CatalogBuilder)
}

public extension BehaviorModule {
    var switchable: Bool { true }
    var enabledByDefault: Bool { true }
    var settings: [SettingSpec] { [] }
    var previews: [BehaviorPreview] { [] }
}
