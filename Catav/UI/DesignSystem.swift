import AppKit
import CatKit
import KeyboardShortcuts
import ServiceManagement
import SwiftUI

extension Color {
    /// The cat's eye gold for text and symbols: bright in dark mode, a deeper orange-gold in light
    /// mode for legible contrast (no green cast).
    static let catavGold = Color(nsColor: NSColor(name: "catavGold") { appearance in
        appearance.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua
            ? NSColor(srgbRed: 0.914, green: 0.847, blue: 0.353, alpha: 1)
            : NSColor(srgbRed: 0.769, green: 0.541, blue: 0.0, alpha: 1)
    })

    /// Gold for filled marks (chart bars): #E0A800 light / #E9D85A dark.
    static let catavGoldFill = Color(nsColor: NSColor(name: "catavGoldFill") { appearance in
        appearance.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua
            ? NSColor(srgbRed: 0.914, green: 0.847, blue: 0.353, alpha: 1)
            : NSColor(srgbRed: 0.878, green: 0.659, blue: 0.0, alpha: 1)
    })
}

extension KeyboardShortcuts.Name {
    static let toggleCat = Self("toggleCat", default: .init(.c, modifiers: [.command, .option, .control]))
}

enum LoginItem {
    static var isEnabled: Bool { SMAppService.mainApp.status == .enabled }

    static func set(_ enabled: Bool) {
        do {
            if enabled { try SMAppService.mainApp.register() } else { try SMAppService.mainApp.unregister() }
        } catch {
            NSLog("Catav: login item change failed: \(error.localizedDescription)")
        }
    }
}

enum Format {
    static func count(_ n: Int) -> String {
        n.formatted(.number.grouping(.automatic))
    }

    static func wpm(_ v: Double?) -> String {
        guard let v, v.isFinite, v > 0 else { return "—" }
        return String(Int(v.rounded()))
    }

    /// "2026-12-01" → "Tue"
    static func weekday(_ dayKey: String) -> String {
        let f = DateFormatter()
        f.dateFormat = "yyyy-MM-dd"
        guard let d = f.date(from: dayKey) else { return dayKey }
        return d.formatted(.dateTime.weekday(.abbreviated))
    }

    static func todayKey(_ date: Date = Date()) -> String {
        let c = Calendar.current.dateComponents([.year, .month, .day], from: date)
        return String(format: "%04d-%02d-%02d", c.year ?? 0, c.month ?? 0, c.day ?? 0)
    }
}

extension CatMood {
    var statusText: String {
        switch self {
        case .typing: String(localized: "Typing with you")
        case .idle: String(localized: "Keeping you company")
        case .drowsy: String(localized: "Getting sleepy")
        case .asleep: String(localized: "Napping")
        case .petting: String(localized: "Purring")
        case .coveringEyes: String(localized: "Not looking")
        case .breakNudge: String(localized: "Time for a stretch")
        case .dragged: String(localized: "Being carried")
        default: String(localized: "Keeping you company")
        }
    }
}
