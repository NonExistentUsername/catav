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
            Tab("Behavior", systemImage: "pawprint", value: .behavior) { BehaviorSettings(settings: model.settings) }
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
    @Environment(\.colorScheme) private var scheme

    var body: some View {
        Form {
            Section {
                CatPreview(theme: settings.theme)
                    .frame(width: 270, height: 270 * 172 / 200)
                    .frame(maxWidth: .infinity)
                    .padding(.vertical, 8)
                    .background(PreviewGradient().padding(-10))
                    .listRowInsets(EdgeInsets())
            }
            Section {
                HStack(alignment: .center) {
                    Text("Fur")
                    Spacer()
                    SwatchPicker(selection: $settings.theme.fur, options: FurColor.allCases, name: \.displayName) { fur in
                        Swatch(fur: fur)
                    }
                }
                HStack(alignment: .center) {
                    Text("Eyes")
                    Spacer()
                    SwatchPicker(selection: $settings.theme.eyes, options: EyeColor.allCases, name: \.displayName) { eye in
                        Swatch(color: Self.eyeColor(eye))
                    }
                }
                HStack(alignment: .center) {
                    Text("Keyboard")
                    Spacer()
                    SwatchPicker(selection: $settings.theme.keyboard, options: KeyboardFinish.allCases, name: \.displayName) { kb in
                        Swatch(color: Self.keyboardColor(kb))
                    }
                }
            }
            Section("Accessory") {
                HStack(spacing: 10) {
                    ForEach(Accessory.allCases, id: \.self) { a in
                        AccessoryTile(accessory: a, fur: settings.theme.fur, eyes: settings.theme.eyes,
                                      isSelected: settings.theme.accessory == a) { settings.theme.accessory = a }
                    }
                }
                .frame(maxWidth: .infinity)
                .padding(.vertical, 4)
            }
        }
        .formStyle(.grouped)
        .scrollDisabled(true)
        .frame(height: 600)
    }

    static func eyeColor(_ e: EyeColor) -> Color { Color(cg: CatTheme(eyes: e).palette.iris.cgColor) }
    static func keyboardColor(_ k: KeyboardFinish) -> Color { Color(cg: CatTheme(keyboard: k).palette.kbBody.cgColor) }
}

/// The same soft stage the onboarding uses, as a list-row background.
struct PreviewGradient: View {
    @Environment(\.colorScheme) private var scheme
    var body: some View {
        LinearGradient(colors: scheme == .dark
            ? [Color(red: 0.20, green: 0.22, blue: 0.33), Color(red: 0.29, green: 0.22, blue: 0.33)]
            : [Color(red: 0.84, green: 0.88, blue: 0.98), Color(red: 0.96, green: 0.88, blue: 0.90)],
            startPoint: .topLeading, endPoint: .bottomTrailing)
    }
}

extension Color {
    init(cg: CGColor) { self.init(nsColor: NSColor(cgColor: cg) ?? .black) }
}

struct SwatchPicker<Option: Hashable, Content: View>: View {
    @Binding var selection: Option
    let options: [Option]
    let name: KeyPath<Option, String>
    @ViewBuilder let content: (Option) -> Content

    var body: some View {
        HStack(spacing: 12) {
            Text(selection[keyPath: name]).foregroundStyle(.secondary).frame(minWidth: 70, alignment: .trailing)
            ForEach(options, id: \.self) { option in
                Button { selection = option } label: {
                    content(option)
                        .padding(3)
                        .overlay {
                            Circle().strokeBorder(Color.accentColor, lineWidth: 2).opacity(selection == option ? 1 : 0)
                        }
                }
                .buttonStyle(.plain)
                .help(option[keyPath: name])
                .accessibilityLabel(option[keyPath: name])
                .accessibilityAddTraits(selection == option ? .isSelected : [])
            }
        }
    }
}

struct Swatch: View {
    var color: Color = .clear
    var fur: FurColor?
    @Environment(\.colorScheme) private var scheme

    var body: some View {
        ZStack {
            if let fur {
                let p = CatTheme(fur: fur).palette
                Circle().fill(Color(cg: p.fur.cgColor))
                if fur == .calico {
                    Circle().fill(Color(cg: p.patchA.cgColor)).frame(width: 12, height: 12).offset(x: -4, y: -4)
                    Circle().fill(Color(cg: p.patchB.cgColor)).frame(width: 9, height: 9).offset(x: 5, y: 4)
                }
            } else {
                Circle().fill(color)
            }
        }
        .frame(width: 22, height: 22)
        .clipShape(Circle())
        .overlay { Circle().strokeBorder(Color.primary.opacity(scheme == .dark ? 0.35 : 0.22), lineWidth: 1) }
    }
}

@MainActor
enum PortraitCache {
    private static var images: [String: CGImage] = [:]
    static func image(_ theme: CatTheme) -> CGImage? {
        let key = "\(theme.fur.rawValue)-\(theme.eyes.rawValue)-\(theme.accessory.rawValue)"
        if let img = images[key] { return img }
        let img = CatView.portrait(theme: theme, pixels: 104)
        images[key] = img
        return img
    }
}

/// A head portrait of the user's own cat wearing the accessory.
struct AccessoryTile: View {
    let accessory: Accessory
    let fur: FurColor
    let eyes: EyeColor
    let isSelected: Bool
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            VStack(spacing: 5) {
                Group {
                    if let img = PortraitCache.image(CatTheme(fur: fur, eyes: eyes, accessory: accessory)) {
                        Image(decorative: img, scale: 2).resizable().interpolation(.high)
                    } else {
                        Color.clear
                    }
                }
                .frame(width: 52, height: 52)
                .background { PreviewGradient().clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous)) }
                .overlay {
                    RoundedRectangle(cornerRadius: 10, style: .continuous)
                        .strokeBorder(isSelected ? Color.accentColor : Color.primary.opacity(0.12), lineWidth: isSelected ? 2 : 0.5)
                }
                Text(accessory.displayName).font(.caption).foregroundStyle(isSelected ? .primary : .secondary)
            }
        }
        .buttonStyle(.plain)
        .accessibilityLabel(accessory.displayName)
        .accessibilityAddTraits(isSelected ? .isSelected : [])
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
                    LabeledContent("Hours") {
                        HStack(spacing: 6) {
                            DatePicker("From", selection: minutes($settings.bedtimeStart), displayedComponents: .hourAndMinute)
                                .labelsHidden()
                            Text("to").foregroundStyle(.secondary)
                            DatePicker("To", selection: minutes($settings.bedtimeEnd), displayedComponents: .hourAndMinute)
                                .labelsHidden()
                        }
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
                Toggle(isOn: $settings.popcornWhileWatching) {
                    Text("Popcorn while I watch videos")
                    Text("The cat stays awake and snacks beside the keyboard. Calls and presentations don't count.")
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
        .frame(height: 520)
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
                HStack(alignment: .top, spacing: 14) {
                    Image(systemName: "lock.shield.fill")
                        .font(.system(size: 32))
                        .symbolRenderingMode(.hierarchical)
                        .foregroundStyle(.green)
                    VStack(alignment: .leading, spacing: 4) {
                        Text("Your typing stays on this Mac").font(.headline)
                        Text("Catav uses keys only to move the paws. Nothing is saved or sent — only daily counts.")
                            .foregroundStyle(.secondary)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                }
                .padding(.vertical, 6)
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
                Toggle("Hide Catav in screenshots and screen sharing", isOn: $settings.hideFromCapture)
            } footer: {
                Text("In password fields the cat covers its eyes — macOS hides those keys from every app. Some command-line prompts aren't protected; use Pause Typing Along there. Hiding from capture is best effort.")
                    .foregroundStyle(.secondary)
            }
            Section {
                LabeledContent("Statistics") {
                    Button("Reset Statistics…", role: .destructive) { confirmReset = true }
                }
            }
        }
        .formStyle(.grouped)
        .scrollDisabled(true)
        .frame(height: 430)
        .confirmationDialog("Reset all typing statistics?", isPresented: $confirmReset) {
            Button("Reset Statistics", role: .destructive) { model.resetStats() }
        } message: {
            Text("Your daily key counts, speed and streak will be erased. This can't be undone.")
        }
    }
}

// MARK: - About

struct AboutSettings: View {
    @State private var showAcknowledgements = false

    var body: some View {
        VStack(spacing: 8) {
            Image(nsImage: NSImage(named: NSImage.applicationIconName) ?? NSImage())
                .resizable()
                .frame(width: 128, height: 128)
            Text("Catav").font(.title2.weight(.semibold))
            Text("Version \(Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "1.0")")
                .font(.callout)
                .foregroundStyle(.secondary)
            Text("A little cat that types with you.")
                .font(.callout)
                .foregroundStyle(.secondary)
                .padding(.top, 2)
            Spacer().frame(height: 10)
            Button("Acknowledgements…") { showAcknowledgements = true }
                .buttonStyle(.link)
                .popover(isPresented: $showAcknowledgements) {
                    VStack(alignment: .leading, spacing: 6) {
                        Text("Acknowledgements").font(.headline)
                        Text("KeyboardShortcuts by Sindre Sorhus — MIT License.").font(.callout).foregroundStyle(.secondary)
                    }
                    .padding(16)
                }
            Text("© 2026 Catav. Made with care for people who type all day.")
                .font(.footnote)
                .foregroundStyle(.secondary)
                .padding(.top, 6)
        }
        .frame(maxWidth: .infinity)
        .padding(.vertical, 28)
        .frame(height: 380)
    }
}
