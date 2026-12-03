import AppKit
import KeyboardShortcuts
import MacShell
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

    /// "2026-12-01" → "Tue" (a stats day key: a Gregorian date).
    static func weekday(_ dayKey: String) -> String {
        let f = DateFormatter()
        f.locale = Locale(identifier: "en_US_POSIX")
        f.calendar = dayCalendar
        f.timeZone = dayCalendar.timeZone
        f.dateFormat = "yyyy-MM-dd"
        guard let d = f.date(from: dayKey) else { return dayKey }
        return d.formatted(.dateTime.weekday(.abbreviated))
    }

    /// `date`'s stats day key, as `StatsStore` names its days (`DayStats.day`): the Gregorian date
    /// in the current time zone, whatever the person's calendar.
    static func todayKey(_ date: Date = Date()) -> String {
        let c = dayCalendar.dateComponents([.year, .month, .day], from: date)
        return String(format: "%04d-%02d-%02d", c.year ?? 0, c.month ?? 0, c.day ?? 0)
    }

    /// Gregorian, in the current time zone: the calendar of the stats' day keys.
    private static var dayCalendar: Calendar {
        var c = Calendar(identifier: .gregorian)
        c.timeZone = .current
        return c
    }
}
