import Foundation

public extension ModuleID {
    static let reactions = ModuleID("reactions")
}

/// Quick reactions to how the person types: a nod at Return, ears flat after a delete spree.
public struct ReactionsModule: BehaviorModule {
    public var id: ModuleID { .reactions }
    public var title: String { String(localized: "Reactions to typing") }
    public var summary: String { String(localized: "Ears forward when you're in the zone, flattened after a run of deletes.") }

    public static let copyPaste = SettingKey<Bool>(.reactions, "copyPaste", default: true)
    public static let save = SettingKey<Bool>(.reactions, "save", default: true)
    public static let heldKey = SettingKey<Bool>(.reactions, "heldKey", default: true)
    public static let capsLock = SettingKey<Bool>(.reactions, "capsLock", default: true)

    public var settings: [SettingSpec] {
        [SettingSpec(Self.copyPaste, title: String(localized: "Copy and paste")),
         SettingSpec(Self.save, title: String(localized: "Save")),
         SettingSpec(Self.heldKey, title: String(localized: "Held keys")),
         SettingSpec(Self.capsLock, title: String(localized: "Caps Lock"))]
    }

    public init() {}

    public func register(into catalog: inout CatalogBuilder) {
        catalog.add(reaction: EnterTapRule())
        catalog.add(reaction: DeleteSpreeRule())
        catalog.add(projection: ShortcutsProjection())
        catalog.add(reaction: CopyPasteRule())
        catalog.add(reaction: SaveRule())
        catalog.add(reaction: HeldKeyRule())
        catalog.add(reaction: CapsShoutRule())
        catalog.add(prop: CopyChip())
        catalog.add(prop: PasteRipple())
    }
}
