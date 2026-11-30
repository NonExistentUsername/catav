import CoreGraphics

public enum Paw: Sendable, Hashable, CaseIterable {
    case left, right
    public var other: Paw { self == .left ? .right : .left }
}

public struct PawAssignment: Sendable, Equatable {
    public let paw: Paw
    /// Where the paw lands, in keyboard units: key center x, a little below the key's top edge.
    public let target: CGPoint
    /// Modifiers stay pressed until released.
    public let hold: Bool
    public let isReturn: Bool
    /// The canonical key the paw presses (aliases resolved), for lighting the right keycap.
    public let code: KeyCode
}

/// Decides which paw presses which key. Never queues: every key gets an answer immediately.
public struct PawPlanner: Sendable {
    public let geometry: KeyboardGeometry
    public private(set) var held: [Paw: KeyCode] = [:]
    private var lastNonSpacePaw: Paw = .left

    public init(geometry: KeyboardGeometry) {
        self.geometry = geometry
    }

    public mutating func keyDown(_ code: KeyCode) -> PawAssignment? {
        if let cap = geometry.cap(for: code) {
            let target = CGPoint(x: cap.rect.midX, y: cap.rect.minY + min(0.25, cap.rect.height / 2))
            switch cap.role {
            case .modifier(let kind, let side):
                let own: Paw = side == .left ? .left : .right
                var paw = own
                if let h = held[own], h != cap.code, held[own.other] == nil { paw = own.other }
                let hold = kind != .capsLock
                if hold { held[paw] = cap.code }
                return PawAssignment(paw: paw, target: target, hold: hold, isReturn: false, code: cap.code)
            case .space:
                let paw = free(preferring: lastNonSpacePaw.other)
                return PawAssignment(paw: paw, target: target, hold: false, isReturn: false, code: cap.code)
            case .character, .special:
                let paw = free(preferring: target.x < geometry.size.width / 2 ? .left : .right)
                lastNonSpacePaw = paw
                return PawAssignment(paw: paw, target: target, hold: false, isReturn: cap.code == .return, code: cap.code)
            }
        }
        if let slot = geometry.stripTarget(for: code) {
            let target = CGPoint(x: slot.midX, y: slot.midY)
            let paw = free(preferring: target.x < geometry.size.width / 2 ? .left : .right)
            lastNonSpacePaw = paw
            return PawAssignment(paw: paw, target: target, hold: false, isReturn: false, code: code)
        }
        return nil
    }

    /// Releases a held modifier. Returns the paw that let go, if any.
    public mutating func keyUp(_ code: KeyCode) -> Paw? {
        let canonical = geometry.cap(for: code)?.code ?? code
        guard let paw = held.first(where: { $0.value == canonical })?.key else { return nil }
        held[paw] = nil
        return paw
    }

    public mutating func releaseAll() { held.removeAll() }

    private func free(preferring paw: Paw) -> Paw {
        if held[paw] != nil, held[paw.other] == nil { return paw.other }
        return paw
    }
}
