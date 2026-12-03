import KeyboardShortcuts
import MacShell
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

/// Generated from the feature modules: one section per switchable feature, with its switch, a ▶
/// for its previews and, while it's on, the options it declares. A new module's options and
/// previews appear here with no UI code.
struct BehaviorSettings: View {
    @Bindable var settings: AppSettings
    /// The window's form scrolls; UI snapshots pass a taller height to show every section.
    var height: CGFloat
    /// The feature whose preview stage is open (one at a time).
    @State private var previewing: ModuleID?

    private let features = BehaviorCatalog.standard.settingsOrder

    init(settings: AppSettings, height: CGFloat = 600, previewing: ModuleID? = nil) {
        self.settings = settings
        self.height = height
        _previewing = State(initialValue: previewing)
    }

    var body: some View {
        ScrollViewReader { proxy in
            form
                .onChange(of: previewing) { _, id in
                    guard let id else { return }
                    DispatchQueue.main.async { withAnimation { proxy.scrollTo(Self.stageID(id)) } }
                }
        }
    }

    private static func stageID(_ id: ModuleID) -> String { "preview-\(id.name)" }

    private var form: some View {
        Form {
            ForEach(features, id: \.id.name) { module in
                Section {
                    titleRow(module)
                    if previewing == module.id {
                        BehaviorPreviewStage(module: module, settings: settings) { previewing = nil }
                            .id(Self.stageID(module.id))
                    }
                    if settings.modules.isOn(module) {
                        ForEach(module.settings.filter { isShown($0, in: module) }, id: \.storageKey) { spec in
                            control(for: spec)
                            if let note = spec.footnote {
                                Text(note).font(.caption).foregroundStyle(.secondary)
                            }
                        }
                    }
                }
            }
        }
        .formStyle(.grouped)
        .frame(height: height)
        .onDisappear { previewing = nil }   // leaving the tab or closing Settings closes the stage
    }

    /// The feature's name and summary, its ▶ (when it has previews) and its switch.
    private func titleRow(_ module: any BehaviorModule) -> some View {
        LabeledContent {
            HStack(spacing: 10) {
                if !module.previews.isEmpty {
                    let open = previewing == module.id
                    Button { previewing = open ? nil : module.id } label: {
                        Image(systemName: open ? "stop.circle" : "play.circle").imageScale(.large)
                    }
                    .buttonStyle(.borderless)
                    .help(open ? "Close preview" : "Preview")
                    .accessibilityLabel(open ? "Close preview" : "Preview \(module.title)")
                }
                Toggle(module.title, isOn: isOn(module)).labelsHidden().toggleStyle(.switch)
            }
        } label: {
            Text(module.title)
            Text(module.summary)
        }
    }

    // MARK: - Controls by kind

    @ViewBuilder
    private func control(for spec: SettingSpec) -> some View {
        switch spec.kind {
        case .toggle:
            Toggle(spec.title, isOn: bool(spec))
        case .choice(let choices):
            let current = number(spec).wrappedValue
            Picker(spec.title, selection: number(spec)) {
                ForEach(choices, id: \.value) { Text($0.label).tag($0.value) }
                if !choices.contains(where: { $0.value == current }) {
                    Text("Custom (\(String(format: "%g", current)))").tag(current)
                }
            }
        case .slider(let range):
            LabeledContent(spec.title) {
                Slider(value: number(spec), in: range).frame(width: 220)
            }
        case .timeOfDay:
            DatePicker(spec.title, selection: timeOfDay(spec), displayedComponents: .hourAndMinute)
        case let .location(latitude, longitude):
            LocationRow(spec: spec, latitude: latitude, longitude: longitude, settings: settings)
        }
    }

    // MARK: - Bindings into the module settings

    private func isOn(_ module: any BehaviorModule) -> Binding<Bool> {
        Binding(get: { settings.modules.isOn(module) }, set: { settings.modules.set(module.id, on: $0) })
    }

    /// Shown unless it depends on a toggle that is off, or a choice set to something else.
    private func isShown(_ spec: SettingSpec, in module: any BehaviorModule) -> Bool {
        settings.modules.shows(spec, in: module.settings)
    }

    private func bool(_ spec: SettingSpec) -> Binding<Bool> {
        Binding(get: { if case .bool(let b) = settings.modules[spec: spec] { b } else { false } },
                set: { settings.modules[spec: spec] = .bool($0) })
    }

    private func number(_ spec: SettingSpec) -> Binding<Double> {
        Binding(get: { if case .number(let n) = settings.modules[spec: spec] { n } else { 0 } },
                set: { settings.modules[spec: spec] = .number($0) })
    }

    private func timeOfDay(_ spec: SettingSpec) -> Binding<Date> {
        let minutes = number(spec)
        return Binding(
            get: { Calendar.current.date(bySettingHour: Int(minutes.wrappedValue) / 60, minute: Int(minutes.wrappedValue) % 60, second: 0, of: Date()) ?? Date() },
            set: {
                let c = Calendar.current.dateComponents([.hour, .minute], from: $0)
                minutes.wrappedValue = Double((c.hour ?? 0) * 60 + (c.minute ?? 0))
            })
    }
}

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
