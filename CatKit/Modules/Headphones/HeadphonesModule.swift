import Foundation

public extension ModuleID {
    static let headphones = ModuleID("headphones")
}

/// Headphones: the cat wears the theme's headphones while the person wears theirs.
public struct HeadphonesModule: BehaviorModule {
    public var id: ModuleID { .headphones }
    public var title: String { String(localized: "Headphones") }
    public var summary: String { String(localized: "Puts on headphones when you're wearing yours.") }

    public init() {}

    public func register(into catalog: inout CatalogBuilder) {
        catalog.add(projection: HeadphonesProjection())
        catalog.add(prop: HeadphonesProp())
        catalog.add(reaction: PutOnHeadphonesRule())
        catalog.add(layer: LayerSpec(name: "headphonesMotion") { _, _ in HeadphonesMotionLayer() }, after: "props")
    }
}
