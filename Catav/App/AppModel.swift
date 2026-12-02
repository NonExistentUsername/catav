import AppKit
import CatKit
import CoreGraphics
import KeyboardShortcuts
import Observation
import QuartzCore

/// Root state: wires keyboard input, activity, stats and settings to the floating cat.
@MainActor
@Observable
final class AppModel {
    let settings = AppSettings()
    let permission = PermissionManager()
    @ObservationIgnored let stats = StatsStore(fileURL: StatsStore.defaultURL)
    @ObservationIgnored let keyboard = KeyboardMonitor()
    @ObservationIgnored let layout = KeyboardLayoutProvider()
    @ObservationIgnored let activity = ActivityMonitor()
    @ObservationIgnored private let videoSensor = VideoSensor()
    /// Tells the cat when the person starts or stops wearing headphones (listeners, no polling).
    @ObservationIgnored private var headphonesSensor: HeadphonesSensor?
    @ObservationIgnored private var activityPolls = 0
    /// What the cat was last told about video (it's only told when this changes).
    @ObservationIgnored private var videoPlaying = false
    @ObservationIgnored private var popcornEnabled = true
    @ObservationIgnored private(set) var window: CatWindowController?
    @ObservationIgnored private var metrics = TypingMetrics()
    @ObservationIgnored private var timers: [Timer] = []
    @ObservationIgnored private let backlightReader = KeyboardBacklightReader()
    @ObservationIgnored private var lastBacklight: Double?? = .none
    @ObservationIgnored private var demo: DemoDriver?
    @ObservationIgnored let purr = PurrSynth()
    @ObservationIgnored let onboarding = OnboardingWindowController()

    // Published for the menu bar UI.
    private(set) var today = DayStats(day: "")
    private(set) var week: [DayStats] = []
    private(set) var streak = 0
    private(set) var recap: WeeklyRecap?
    private(set) var currentWPM: Double?
    private(set) var secureInputApp: String?
    private(set) var secureInputOn = false
    private(set) var catMode: Mode = .idle

    func start() {
        try? stats.load()
        refreshStats()

        let w = CatWindowController(model: self)
        window = w
        headphonesSensor = HeadphonesSensor { [weak self] on in self?.window?.catView.receive(HeadphonesChanged(on: on)) }
        keyboard.onEvent = { [weak self] e in self?.handle(e) }
        permission.onGranted = { [weak self] in self?.keyboard.start() ?? false }
        permission.onRevoked = { [weak self] in
            self?.keyboard.stop()
            self?.window?.catView.receive(ModifiersReported(modifiers: []))
        }
        if permission.state == .granted, !keyboard.start() { permission.markNeedsRelaunch() }
        permission.startPolling(interval: permission.state == .granted ? 3 : 1)
        layout.onChange = { [weak self] in
            guard let self, let cat = self.window?.catView else { return }
            if cat.geometry.layout != self.layout.geometry.layout { cat.geometry = self.layout.geometry }
            cat.labels = self.layout.labels
        }

        w.catView.onPurrChanged = { [weak self] purring in
            guard let self else { return }
            self.purr.volume = Float(self.settings.modules[PettingModule.purrVolume])
            if purring, self.purrAllowed { self.purr.start() } else { self.purr.stop() }
        }
        KeyboardShortcuts.onKeyUp(for: .toggleCat) { [weak self] in
            MainActor.assumeIsolated { self?.toggleCat() }
        }
        if settings.catVisible { w.show(animated: true) }
        if !settings.onboardingDone, UserDefaults.standard.string(forKey: "CatavDemo") == nil {
            onboarding.show(model: self)
        }
        startTimers()
        startDemoIfRequested()
        observeSettings()
        observeAccessibility()
        applyEnvironment()
    }

    func stop() {
        try? stats.save()
        keyboard.stop()
    }

    // MARK: Input

    func handle(_ e: KeyEvent) {
        window?.catView.handle(e)
        guard e.kind == .down, !e.isRepeat else { return }
        stats.recordKey(at: Date(), producesCharacter: e.producesCharacter)
        metrics.record(KeyInput(e), at: CACurrentMediaTime())
    }

    // MARK: Actions

    func toggleCat() { window?.toggle() }

    func setCatVisible(_ visible: Bool) {
        guard visible != settings.catVisible else { return }
        window?.toggle()
    }

    func napNow() { window?.catView.receive(NapRequested()) }

    /// Petting is on and "Purr when petted" is on.
    private var purrAllowed: Bool { settings.modules.isOn(PettingModule()) && settings.modules[PettingModule.purr] }

    func resetStats() {
        stats.reset()
        refreshStats()
    }

    /// Representative numbers for UI snapshots (`-CatavSnapshotUI`).
    func applySnapshotSample() {
        let cal = Calendar.current
        let now = Date()
        let samples = [6240, 9310, 4410, 11870, 8020, 2350, 7480]
        week = samples.enumerated().map { i, keys in
            let d = cal.date(byAdding: .day, value: i - 6, to: now)!
            var s = DayStats(day: Format.todayKey(d))
            s.keys = keys
            return s
        }
        today = week.last!
        today.wpmSum = 68 * 3; today.wpmCount = 3
        streak = 12
        currentWPM = 72
        catMode = .typing
    }

    // MARK: Internals

    private func startTimers() {
        timers.append(Timer.scheduledTimer(withTimeInterval: 0.5, repeats: true) { [weak self] _ in
            MainActor.assumeIsolated { self?.pollActivity() }
        })
        timers.append(Timer.scheduledTimer(withTimeInterval: 2, repeats: true) { [weak self] _ in
            MainActor.assumeIsolated { self?.sampleTyping() }
        })
        timers.append(Timer.scheduledTimer(withTimeInterval: 30, repeats: true) { [weak self] _ in
            MainActor.assumeIsolated {
                guard let self else { return }
                try? self.stats.save()
                self.applyEnvironment()
            }
        })
    }

    private func pollActivity() {
        activity.poll()
        let cat = window?.catView
        cat?.receive(ActivityReport(sinceAnyInput: activity.secondsSinceAnyInput, sinceKeyboard: activity.secondsSinceKeyboard))
        cat?.receive(Self.localTime(Date()))
        if secureInputOn != activity.secureInputOn {
            secureInputOn = activity.secureInputOn
            cat?.receive(SecureInputChanged(on: secureInputOn))
        }
        if secureInputApp != activity.secureInputAppName { secureInputApp = activity.secureInputAppName }
        if let mode = cat?.mode, mode != catMode { catMode = mode }
        // Lost modifier key-ups (screen lock, ⌘-Tab into a password field): trust the system state.
        cat?.receive(ModifiersReported(modifiers: Self.modifiers(CGEventSource.flagsState(.combinedSessionState))))
        activityPolls += 1
        if activityPolls % 4 == 0 { pollVideo() }   // every 2 s
        if activityPolls % 2 == 0 { pollBacklight() }   // every second
    }

    /// Keyboard backlight: tells the cat this Mac's backlight level, read about once a second (and at
    /// once on entering Sync) only while the feature is on and set to Sync; sent on a change. Leaving
    /// Sync, the cat forgets the level itself, and the next Sync starts with a fresh one.
    private func pollBacklight() {
        guard KeyboardBacklightModule.wantsReadings(settings.modules), let cat = window?.catView else {
            lastBacklight = .none
            return
        }
        let level = backlightReader.level()
        if KeyboardBacklightModule.shouldReport(old: lastBacklight, new: level) {
            lastBacklight = .some(level)
            cat.receive(KeyboardBacklightChanged(level: level))
        }
    }

    /// Popcorn: tells the cat when a video starts or stops. The sensor only runs while the setting is
    /// on and the cat is on screen.
    private func pollVideo() {
        if settings.modules.isOn(PopcornModule()) != popcornEnabled {
            popcornEnabled = settings.modules.isOn(PopcornModule())
            if !popcornEnabled {   // the switch (in the config) took the bucket away at once; this lets a stale session end
                videoPlaying = false
                window?.catView.receive(VideoPlayingChanged(on: false))
            }
        }
        let catOnScreen = window.map { !$0.catView.isPaused } ?? false
        let playing = popcornEnabled && catOnScreen && videoSensor.poll()
        guard playing != videoPlaying else { return }
        videoPlaying = playing
        window?.catView.receive(VideoPlayingChanged(on: playing))
    }

    private var lastWPMSample: TimeInterval = 0

    private func sampleTyping() {
        let now = CACurrentMediaTime()
        let wpm = metrics.wpm(at: now)
        currentWPM = wpm
        if let wpm, now - lastWPMSample >= 5 {
            lastWPMSample = now
            stats.recordWPM(wpm, at: Date())
        }
        refreshStats()
    }

    /// The local date and time as numbers, for seasonal touches.
    private static func localTime(_ date: Date) -> LocalTime {
        LocalTime.make(at: date, timeZone: .current, region: Locale.current.region?.identifier)
    }

    private static func modifiers(_ f: CGEventFlags) -> ModifierSet {
        var m: ModifierSet = []
        if f.contains(.maskShift) { m.insert(.shift) }
        if f.contains(.maskControl) { m.insert(.control) }
        if f.contains(.maskAlternate) { m.insert(.option) }
        if f.contains(.maskCommand) { m.insert(.command) }
        if f.contains(.maskSecondaryFn) { m.insert(.function) }
        return m
    }

    func refreshStats() {
        let now = Date()
        today = stats.today(now)
        week = stats.week(endingOn: now)
        streak = stats.streak(asOf: now)
        recap = stats.recap(for: now)
    }

    /// Bedtime, Reduce Motion and Increase Contrast follow the system and the clock.
    func applyEnvironment() {
        guard let cat = window?.catView else { return }
        cat.bedtime = settings.isBedtime(Date())
        let ws = NSWorkspace.shared
        cat.reduceMotion = ws.accessibilityDisplayShouldReduceMotion
        var theme = settings.theme
        theme.increaseContrast = ws.accessibilityDisplayShouldIncreaseContrast
        if cat.theme != theme { cat.theme = theme }
    }

    private func observeSettings() {
        withObservationTracking {
            _ = settings.theme; _ = settings.size; _ = settings.showKeyPopups; _ = settings.modules
            _ = settings.mirroringPaused; _ = settings.hideFromCapture
        } onChange: { [weak self] in
            DispatchQueue.main.async {
                MainActor.assumeIsolated {
                    guard let self else { return }
                    self.window?.applySettings()
                    self.applyEnvironment()
                    if !self.purrAllowed { self.purr.stop() } else { self.purr.volume = Float(self.settings.modules[PettingModule.purrVolume]) }
                    self.pollVideo()   // popcorn off: the switch already hid the bucket and mood; this starts the 20 s gap
                    self.pollBacklight()   // entering Sync: a fresh level at once (the cat forgot the old one)
                    self.observeSettings()
                }
            }
        }
    }

    private func observeAccessibility() {
        NSWorkspace.shared.notificationCenter.addObserver(
            forName: NSWorkspace.accessibilityDisplayOptionsDidChangeNotification, object: nil, queue: .main
        ) { [weak self] _ in MainActor.assumeIsolated { self?.applyEnvironment() } }
    }

    private func startDemoIfRequested() {
        guard let mode = UserDefaults.standard.string(forKey: "CatavDemo") else { return }
        switch mode {
        case "sleep":
            var c = settings.brainConfig
            c.sleepDelay = 20
            window?.catView.config = c
        default:
            demo = DemoDriver { [weak self] e in self?.handle(e) }
            demo?.start()
        }
    }
}

/// Debug aid (`-CatavDemo typing`): types a loop of text at ~80 WPM through the real input path.
@MainActor
final class DemoDriver {
    private let emit: (KeyEvent) -> Void
    private var timer: Timer?
    private var index = 0
    private let text = Array("the quick brown fox jumps over the lazy dog. pack my box with five dozen liquor jugs. ")

    init(emit: @escaping (KeyEvent) -> Void) { self.emit = emit }

    func start() {
        timer = Timer.scheduledTimer(withTimeInterval: 0.15, repeats: true) { [weak self] _ in
            MainActor.assumeIsolated { self?.step() }
        }
    }

    private func step() {
        let ch = text[index % text.count]
        index += 1
        guard let code = DemoKeys.code(for: ch) else { return }
        let s = String(ch)
        emit(KeyEvent(kind: .down, code: code, characters: s, time: 0))
        Timer.scheduledTimer(withTimeInterval: 0.07, repeats: false) { [weak self] _ in
            MainActor.assumeIsolated { self?.emit(KeyEvent(kind: .up, code: code, characters: s, time: 0)) }
        }
    }
}
