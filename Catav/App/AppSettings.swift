import CatKit
import Foundation
import Observation

enum CatSize: String, CaseIterable, Identifiable {
    case small, medium, large
    var id: String { rawValue }
    var width: CGFloat {
        switch self {
        case .small: 140
        case .medium: 180
        case .large: 240
        }
    }
    var title: String { rawValue.capitalized }
    var canvasSize: CGSize { CGSize(width: width, height: (width * 172 / 200).rounded()) }
}

/// User preferences, persisted in UserDefaults under `catav.*`.
@MainActor
@Observable
final class AppSettings {
    @ObservationIgnored private let defaults: UserDefaults

    var size: CatSize { didSet { defaults.set(size.rawValue, forKey: "catav.size") } }
    var displayID: UInt32? { didSet { defaults.set(displayID.map { Int($0) }, forKey: "catav.displayID") } }
    var anchor: CornerAnchor? { didSet { store(anchor, "catav.anchor") } }
    var hideInFullScreen: Bool { didSet { defaults.set(hideInFullScreen, forKey: "catav.hideInFullScreen") } }
    var hideFromCapture: Bool { didSet { defaults.set(hideFromCapture, forKey: "catav.hideFromCapture") } }
    var showKeyPopups: Bool { didSet { defaults.set(showKeyPopups, forKey: "catav.showKeyPopups") } }
    var theme: CatTheme { didSet { store(theme, "catav.theme") } }
    /// Every feature's switch and options (Settings › Behavior), stored per module.
    var modules: ModuleSettings {
        didSet { ModuleSettingsStore.save(modules, to: defaults, modules: BehaviorCatalog.standard.modules) }
    }
    var mirroringPaused: Bool { didSet { defaults.set(mirroringPaused, forKey: "catav.mirroringPaused") } }
    var catVisible: Bool { didSet { defaults.set(catVisible, forKey: "catav.catVisible") } }
    var onboardingDone: Bool { didSet { defaults.set(onboardingDone, forKey: "catav.onboardingDone") } }

    init(defaults: UserDefaults = .standard) {
        self.defaults = defaults
        func bool(_ k: String, _ d: Bool) -> Bool { defaults.object(forKey: k) as? Bool ?? d }
        func double(_ k: String, _ d: Double) -> Double { defaults.object(forKey: k) as? Double ?? d }
        func int(_ k: String, _ d: Int) -> Int { defaults.object(forKey: k) as? Int ?? d }
        size = CatSize(rawValue: defaults.string(forKey: "catav.size") ?? "") ?? .medium
        displayID = (defaults.object(forKey: "catav.displayID") as? Int).map { UInt32($0) }
        anchor = Self.load(defaults, "catav.anchor")
        hideInFullScreen = bool("catav.hideInFullScreen", false)
        hideFromCapture = bool("catav.hideFromCapture", false)
        showKeyPopups = bool("catav.showKeyPopups", true)
        theme = Self.load(defaults, "catav.theme") ?? .ink
        ModuleSettingsStore.migrateLegacyKeys(in: defaults)
        modules = ModuleSettingsStore.load(from: defaults, modules: BehaviorCatalog.standard.modules)
        mirroringPaused = bool("catav.mirroringPaused", false)
        catVisible = bool("catav.catVisible", true)
        onboardingDone = bool("catav.onboardingDone", false)
    }

    var brainConfig: BrainConfig {
        var c = BrainConfig()
        c.modules = modules
        c.mirroringPaused = mirroringPaused
        return c
    }

    func isBedtime(_ date: Date, calendar: Calendar = .current) -> Bool {
        let c = calendar.dateComponents([.hour, .minute], from: date)
        return SleepModule.isBedtime(modules, minuteOfDay: (c.hour ?? 0) * 60 + (c.minute ?? 0))
    }

    private func store<T: Encodable>(_ value: T?, _ key: String) {
        if let value, let data = try? JSONEncoder().encode(value) { defaults.set(data, forKey: key) } else { defaults.removeObject(forKey: key) }
    }

    private static func load<T: Decodable>(_ d: UserDefaults, _ key: String) -> T? {
        d.data(forKey: key).flatMap { try? JSONDecoder().decode(T.self, from: $0) }
    }
}
