import CatKit
import Foundation

/// The illustrator's art, when the app bundle carries one (`Resources/CatArt`, made by
/// `catart import`). Without it the code-drawn cat is used and every option stays available.
@MainActor
enum AppArt {
    static let library: ArtLibrary? = Bundle.main.url(forResource: "CatArt", withExtension: nil)
        .flatMap { try? ArtLibrary(directory: $0) }

    static var coats: [FurColor] { library?.availableCoats ?? FurColor.allCases }
    static var accessories: [Accessory] { library?.availableAccessories ?? Accessory.allCases }

    /// What the cat should show for a saved theme.
    static func resolve(_ t: CatTheme) -> CatTheme { t.resolved(coats: coats, accessories: accessories) }
}
