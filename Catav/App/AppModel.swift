import AppKit
import CoreGraphics
import KeyboardShortcuts
import MacShell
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
    /// The polled sensors (backlight, video): read only while the cat wants them (`SenseLoop`).
    @ObservationIgnored private var senses: SenseLoop?
    /// When the Mac went to sleep (wall clock), to tell the cat how long it slept on waking.
    @ObservationIgnored private var sleptAt: Date?
    @ObservationIgnored private(set) var window: CatWindowController?
    @ObservationIgnored private var timers: [Timer] = []
    @ObservationIgnored private let backlightReader = KeyboardBacklightReader()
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
        senses = makeSenses()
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
        observeSleep()
        applyEnvironment()
    }

    func stop() {
        try? stats.save()
        keyboard.stop()
    }

    // MARK: Input

    func handle(_ e: KeyEvent) {
        window?.catView.handle(e)
        // The store counts non-repeat presses and, from the key itself, what feeds the typing speed.
        stats.recordKey(e, at: Date())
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
        tickSenses()
    }

    /// The polled sensors, each declared once (`SenseLoop` reads it only while wanted, at once when
    /// it becomes wanted, and sends only changes):
    /// - the keyboard backlight, about once a second while the feature is on and set to Sync (on
    ///   leaving Sync the cat forgets the level itself; the next Sync starts with a fresh one);
    /// - video, every 2 s while Popcorn or Music is on and the cat is on screen (a browser video isn't
    ///   music); when that stops, the cat is told the video stopped (a session ends, the bucket leaves).
    private func makeSenses() -> SenseLoop {
        let loop = SenseLoop { [weak self] in self?.window?.catView.receive($0) }
        let backlight = backlightReader, video = videoSensor
        loop.add(PolledSense(every: 2, wanted: { settings, _ in KeyboardBacklightModule.wantsReadings(settings) },
                             read: { backlight.level() }, changed: KeyboardBacklightModule.shouldReport,
                             stimulus: { KeyboardBacklightChanged(level: $0) }))
        loop.add(PolledSense(every: 4, wanted: { settings, onScreen in VideoSense.wanted(settings) && onScreen },
                             read: { video.poll() }, stimulus: { VideoPlayingChanged(on: $0) }, offReading: false))
        // The battery, every 30 s while the feature is on (whole-percent changes and the charger only).
        let battery = BatterySensor()
        loop.add(PolledSense(every: 60, wanted: { settings, _ in settings.isOn(BatteryModule()) },
                             read: { battery.read() }, changed: BatteryReading.changed,
                             stimulus: { BatteryChanged(level: $0.level, charging: $0.charging) },
                             offReading: BatteryReading(level: nil, charging: false)))   // the next reading is a fresh baseline
        // Which kinds of apps play sound (music players, browsers) and whether the microphone is in
        // use, every 2 s while the feature is on and the cat is on screen.
        let audio = AudioActivitySensor()
        loop.add(PolledSense(every: 4, wanted: { settings, onScreen in settings.isOn(MusicModule()) && onScreen },
                             read: { audio.read() }, stimulus: { AudioActivityChanged(activity: $0) }, offReading: AudioActivity.none))
        return loop
    }

    /// Every 0.5 s and on every settings change.
    private func tickSenses() {
        senses?.tick(settings: settings.modules, catOnScreen: window.map { !$0.catView.isPaused } ?? false)
    }

    private var lastWPMSample: TimeInterval = 0

    private func sampleTyping() {
        // The typing speed is on the keys' clock (the wall clock); the sampling gap on the media
        // clock, which doesn't jump.
        let wpm = stats.wpm(at: Date())
        currentWPM = wpm
        let now = CACurrentMediaTime()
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
        if f.contains(.maskAlphaShift) { m.insert(.capsLock) }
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
                    self.tickSenses()   // a sense just wanted is read at once; one no longer wanted says so
                    self.observeSettings()
                }
            }
        }
    }

    /// The cat's clock stops while the Mac sleeps; on waking it's told how long it slept (Welcome back).
    private func observeSleep() {
        let center = NSWorkspace.shared.notificationCenter
        center.addObserver(forName: NSWorkspace.willSleepNotification, object: nil, queue: .main) { [weak self] _ in
            MainActor.assumeIsolated { self?.sleptAt = Date() }
        }
        center.addObserver(forName: NSWorkspace.didWakeNotification, object: nil, queue: .main) { [weak self] _ in
            MainActor.assumeIsolated {
                guard let self, let at = self.sleptAt else { return }
                self.sleptAt = nil
                self.window?.catView.receive(MacSlept(duration: Date().timeIntervalSince(at)))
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
