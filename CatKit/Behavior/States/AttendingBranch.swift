import Foundation

public extension StateSpec {
    /// Something about the person has the cat's attention (a password, a stroke, a break).
    static let attending = StateSpec(id: .attending, parent: .awake, gaze: LookAtUser())
}
