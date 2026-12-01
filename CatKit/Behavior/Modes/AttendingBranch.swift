import Foundation

public extension ModeSpec {
    /// Something about the person has the cat's attention (a password, a stroke, a break).
    static let attending = ModeSpec(id: .attending, parent: .awake, traits: [UsesGaze(LookAtUser())])
}
