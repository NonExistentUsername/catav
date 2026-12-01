import CatKit
import KeyboardShortcuts
import SwiftUI

enum SettingsTab: String, CaseIterable {
    case general, cat, behavior, privacy, about
}

struct SettingsView: View {
    let model: AppModel
    @State private var tab: SettingsTab = .general

    var body: some View {
        TabView(selection: $tab) {
            Tab("General", systemImage: "gearshape", value: .general) { GeneralSettings(model: model) }
            Tab("Cat", systemImage: "cat", value: .cat) { CatSettings(settings: model.settings) }
            Tab("Behavior", systemImage: "sparkles", value: .behavior) { BehaviorSettings(settings: model.settings) }
            Tab("Privacy", systemImage: "hand.raised", value: .privacy) { PrivacySettings(model: model) }
            Tab("About", systemImage: "info.circle", value: .about) { AboutSettings() }
        }
        .frame(width: 560)
    }
}

// MARK: - General

struct GeneralSettings: View {
    let model: AppModel
    @State private var openAtLogin = LoginItem.isEnabled

    var body: some View {
        @Bindable var settings = model.settings
        Form {
            Section {
                Toggle("Open at login", isOn: $openAtLogin)
                    .onChange(of: openAtLogin) { _, on in LoginItem.set(on) }
            }
            Section {
                Picker("Size", selection: $settings.size) {
                    ForEach(CatSize.allCases) { Text($0.title).tag($0) }
                }
                .pickerStyle(.segmented)
                Picker("Display", selection: Binding(
                    get: { settings.displayID ?? 0 },
                    set: { model.window?.moveToDisplay($0 == 0 ? nil : $0) })) {
                    Text("Main Display").tag(UInt32(0))
                    ForEach(NSScreen.screens, id: \.displayID) { s in Text(s.localizedName).tag(s.displayID) }
                }
                Toggle("Show typed characters above keys", isOn: $settings.showKeyPopups)
            } header: {
                Text("Cat")
            } footer: {
                Text("Hold ⌥ Option and drag the cat to move it anywhere on screen.")
                    .foregroundStyle(.secondary)
            }
            Section("Visibility") {
                KeyboardShortcuts.Recorder("Show or hide the cat", name: .toggleCat)
                Toggle("Hide when an app is in full screen", isOn: $settings.hideInFullScreen)
            }
        }
        .formStyle(.grouped)
        .scrollDisabled(true)
        .frame(height: 400)
    }
}

// MARK: - Cat

struct CatSettings: View {
    @Bindable var settings: AppSettings

    var body: some View {
        Form {
            Section {
                PreviewStage {
                    CatPreview(theme: settings.theme)
                        .frame(width: 230, height: 230 * 172 / 200)
                }
                .listRowInsets(EdgeInsets())
            }
            Section {
                LabeledContent("Fur") {
                    SwatchPicker(selection: $settings.theme.fur, options: FurColor.allCases) { fur in
                        Swatch(colors: Self.furColors(fur), label: fur.displayName)
                    }
                }
                LabeledContent("Eyes") {
                    SwatchPicker(selection: $settings.theme.eyes, options: EyeColor.allCases) { eye in
                        Swatch(colors: [Self.eyeColor(eye)], label: eye.displayName)
                    }
                }
                LabeledContent("Keyboard") {
                    SwatchPicker(selection: $settings.theme.keyboard, options: KeyboardFinish.allCases) { kb in
                        Swatch(colors: [Self.keyboardColor(kb)], label: kb.displayName)
                    }
                }
                Picker("Accessory", selection: $settings.theme.accessory) {
                    ForEach(Accessory.allCases, id: \.self) { a in
                        Label(a.displayName, systemImage: Self.accessorySymbol(a)).tag(a)
                    }
                }
            }
        }
        .formStyle(.grouped)
        .scrollDisabled(true)
        .frame(height: 520)
    }

    static func furColors(_ f: FurColor) -> [Color] {
        let p = CatTheme(fur: f).palette
        return f == .calico ? [Color(cg: p.fur.cgColor), Color(cg: p.patchA.cgColor), Color(cg: p.patchB.cgColor)] : [Color(cg: p.fur.cgColor)]
    }
    static func eyeColor(_ e: EyeColor) -> Color { Color(cg: CatTheme(eyes: e).palette.iris.cgColor) }
    static func keyboardColor(_ k: KeyboardFinish) -> Color { Color(cg: CatTheme(keyboard: k).palette.kbBody.cgColor) }
    static func accessorySymbol(_ a: Accessory) -> String {
        switch a {
        case .none: "circle.slash"
        case .headphones: "headphones"
        case .scarf: "wind"
        case .bowTie: "gift"
        case .glasses: "eyeglasses"
        }
    }
}

extension Color {
    init(cg: CGColor) { self.init(nsColor: NSColor(cgColor: cg) ?? .black) }
}

struct SwatchPicker<Option: Hashable, Content: View>: View {
    @Binding var selection: Option
    let options: [Option]
    @ViewBuilder let content: (Option) -> Content

    var body: some View {
        HStack(spacing: 10) {
            ForEach(options, id: \.self) { option in
                Button { selection = option } label: {
                    content(option)
                        .overlay {
                            Circle()
                                .strokeBorder(Color.accentColor, lineWidth: 2)
                                .padding(-3.5)
                                .opacity(selection == option ? 1 : 0)
                        }
                }
                .buttonStyle(.plain)
            }
        }
    }
}

struct Swatch: View {
    let colors: [Color]
    let label: String

    var body: some View {
        ZStack {
            if colors.count > 1 {
                Circle().fill(colors[0])
                Circle().trim(from: 0.05, to: 0.35).fill(colors[1])
                Circle().trim(from: 0.55, to: 0.8).fill(colors[2])
            } else {
                Circle().fill(colors[0])
            }
            Circle().strokeBorder(.separator, lineWidth: 0.5)
        }
        .frame(width: 20, height: 20)
        .help(label)
        .accessibilityLabel(label)
    }
}

// MARK: - Behavior

struct BehaviorSettings: View {
    @Bindable var settings: AppSettings

    private static let sleepOptions: [TimeInterval] = [30, 60, 120, 180, 300, 600, 900]
    private static let breakOptions: [TimeInterval] = [25 * 60, 50 * 60, 90 * 60]

    var body: some View {
        Form {
            Section {
                Picker("Fall asleep after", selection: $settings.sleepDelay) {
                    ForEach(Self.sleepOptions, id: \.self) { Text(Self.duration($0)).tag($0) }
                }
                Toggle("Bedtime", isOn: $settings.bedtimeEnabled)
                if settings.bedtimeEnabled {
                    HStack {
                        DatePicker("From", selection: minutes($settings.bedtimeStart), displayedComponents: .hourAndMinute)
                        DatePicker("to", selection: minutes($settings.bedtimeEnd), displayedComponents: .hourAndMinute)
                    }
                }
            } header: {
                Text("Sleep")
            } footer: {
                Text("Any keyboard or mouse activity keeps the cat awake. At bedtime it gets sleepy sooner.")
                    .foregroundStyle(.secondary)
            }
            Section {
                Toggle(isOn: $settings.reactionsEnabled) {
                    Text("React to how I type")
                    Text("Ears forward when you're in the zone, flattened after a run of deletes.")
                }
                Toggle(isOn: $settings.breakRemindersEnabled) {
                    Text("Remind me to take breaks")
                    Text("After long stretches of typing, the cat stretches and looks at you. No notifications.")
                }
                if settings.breakRemindersEnabled {
                    Picker("Every", selection: $settings.breakInterval) {
                        ForEach(Self.breakOptions, id: \.self) { Text(Self.duration($0)).tag($0) }
                    }
                }
            }
            Section {
                Toggle("Purr when petted", isOn: $settings.purrEnabled)
                if settings.purrEnabled {
                    LabeledContent("Volume") {
                        HStack {
                            Image(systemName: "speaker.fill").foregroundStyle(.secondary)
                            Slider(value: $settings.purrVolume, in: 0.05...1)
                            Image(systemName: "speaker.wave.3.fill").foregroundStyle(.secondary)
                        }
                        .frame(width: 220)
                    }
                }
            } header: {
                Text("Sound")
            } footer: {
                Text("Stroke the cat by moving the pointer back and forth over its head.")
                    .foregroundStyle(.secondary)
            }
        }
        .formStyle(.grouped)
        .frame(height: 470)
    }

    static func duration(_ t: TimeInterval) -> String {
        Duration.seconds(t).formatted(.units(allowed: [.hours, .minutes, .seconds], width: .wide))
    }

    private func minutes(_ binding: Binding<Int>) -> Binding<Date> {
        Binding(
            get: { Calendar.current.date(bySettingHour: binding.wrappedValue / 60, minute: binding.wrappedValue % 60, second: 0, of: Date()) ?? Date() },
            set: {
                let c = Calendar.current.dateComponents([.hour, .minute], from: $0)
                binding.wrappedValue = (c.hour ?? 0) * 60 + (c.minute ?? 0)
            })
    }
}

// MARK: - Privacy

struct PrivacySettings: View {
    let model: AppModel
    @State private var confirmReset = false

    var body: some View {
        @Bindable var settings = model.settings
        Form {
            Section {
                VStack(alignment: .leading, spacing: 8) {
                    Label {
                        Text("Your typing stays on this Mac").font(.headline)
                    } icon: {
                        Image(systemName: "lock.shield.fill").foregroundStyle(.green)
                    }
                    Text("Catav sees which keys you press only to move the cat's paws, in the moment. It never saves, logs or sends what you type, and it has no internet access. Statistics are simple counts.")
                        .foregroundStyle(.secondary)
                        .fixedSize(horizontal: false, vertical: true)
                }
                .padding(.vertical, 4)
            }
            Section("Keyboard Access") {
                LabeledContent {
                    Button("Open System Settings…") { model.permission.openSettings() }
                } label: {
                    Label {
                        Text(model.permission.state == .granted ? "Input Monitoring is allowed" : "Input Monitoring is not allowed")
                    } icon: {
                        Image(systemName: model.permission.state == .granted ? "checkmark.circle.fill" : "exclamationmark.circle.fill")
                            .foregroundStyle(model.permission.state == .granted ? .green : .orange)
                    }
                }
            }
            Section {
                Text("When you type in a password field, macOS hides your keys from every app, so the cat covers its eyes and looks away. A few password prompts, such as some command-line prompts, aren't protected this way. Use Pause Key Mirroring in the menu if you want the cat to keep still.")
                    .foregroundStyle(.secondary)
                    .fixedSize(horizontal: false, vertical: true)
            } header: {
                Text("Passwords")
            }
            Section {
                Toggle("Hide Catav in screenshots and screen sharing", isOn: $settings.hideFromCapture)
            } footer: {
                Text("Best effort: some recording apps may still capture the cat.")
                    .foregroundStyle(.secondary)
            }
            Section {
                LabeledContent("Statistics") {
                    Button("Reset Statistics…", role: .destructive) { confirmReset = true }
                }
            }
        }
        .formStyle(.grouped)
        .frame(height: 560)
        .confirmationDialog("Reset all typing statistics?", isPresented: $confirmReset) {
            Button("Reset Statistics", role: .destructive) { model.resetStats() }
        } message: {
            Text("Your daily key counts, speed and streak will be erased. This can't be undone.")
        }
    }
}

// MARK: - About

struct AboutSettings: View {
    var body: some View {
        VStack(spacing: 10) {
            Image(nsImage: NSApp.applicationIconImage ?? NSImage())
                .resizable()
                .frame(width: 96, height: 96)
            Text("Catav").font(.title2.weight(.semibold))
            Text("Version \(Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "1.0")")
                .font(.callout)
                .foregroundStyle(.secondary)
            Text("A little cat that types with you.")
                .font(.callout)
            Spacer().frame(height: 6)
            Text("Made with care for people who type all day.")
                .font(.footnote)
                .foregroundStyle(.tertiary)
        }
        .frame(maxWidth: .infinity)
        .padding(.vertical, 36)
        .frame(height: 300)
    }
}
