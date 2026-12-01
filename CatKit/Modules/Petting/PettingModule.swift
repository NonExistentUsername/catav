import Foundation

public extension ModuleID {
    static let petting = ModuleID("petting")
}

/// Being stroked: purring and kneading.
public struct PettingModule: BehaviorModule {
    public var id: ModuleID { .petting }
    public var title: String { String(localized: "Petting") }
    public var summary: String { String(localized: "Stroke the cat by moving the pointer back and forth over its head.") }

    public init() {}

    public func register(into catalog: inout CatalogBuilder) {
        catalog.add(.petting)
        catalog.add(clip: .knead)
    }
}
