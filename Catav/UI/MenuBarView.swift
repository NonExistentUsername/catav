import Charts
import MacShell
import SwiftUI

/// The menu bar popover: today at a glance, the week, and the few controls people reach for.
struct MenuBarView: View {
    @Bindable var model: AppModel
    @Environment(\.openSettings) private var openSettings
    @State private var selectedDay: String?

    private var needsAccess: Bool { model.permission.state != .granted }

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            header
            notices
            Group {
                todayTiles
                weekChart
            }
            .opacity(needsAccess ? 0.45 : 1)
            if let recap = model.recap, !needsAccess { RecapCard(recap: recap) }
            Divider().padding(.horizontal, -2)
            VStack(spacing: 0) {
                ToggleRow(title: "Pause Typing Along", systemImage: "pause.circle", isOn: Bindable(model.settings).mirroringPaused)
                if model.settings.modules.isOn(SleepModule()) {
                    MenuRow(title: "Nap Now", systemImage: "moon.zzz") { model.napNow() }
                        .disabled(!model.settings.catVisible)
                }
            }
            Divider().padding(.horizontal, -2)
            VStack(spacing: 0) {
                MenuRow(title: "Settings…", systemImage: "gearshape", shortcut: "⌘,") {
                    NSApp.activate()
                    openSettings()
                }
                .keyboardShortcut(",", modifiers: .command)
                MenuRow(title: "Quit Catav", systemImage: "power", shortcut: "⌘Q") { NSApp.terminate(nil) }
                    .keyboardShortcut("q", modifiers: .command)
            }
        }
        .padding(14)
        .frame(width: 304)
    }

    private var header: some View {
        HStack(spacing: 10) {
            VStack(alignment: .leading, spacing: 1) {
                Text("Catav").font(.headline)
                Text(model.settings.catVisible ? model.catMode.statusText : String(localized: "Hidden"))
                    .font(.subheadline)
                    .foregroundStyle(.secondary)
                    .contentTransition(.opacity)
            }
            Spacer()
            Toggle("Show Cat", isOn: Binding(get: { model.settings.catVisible }, set: { model.setCatVisible($0) }))
                .labelsHidden()
                .toggleStyle(.switch)
                .controlSize(.small)
                .help("Show or hide the cat (⌃⌥⌘C)")
        }
    }

    private var todayTiles: some View {
        HStack(spacing: 8) {
            StatTile(label: "Keys Today", value: Format.count(model.today.keys))
            StatTile(label: "WPM", value: Format.wpm(model.currentWPM ?? model.today.averageWPM),
                     detail: model.today.averageWPM.map { "avg \(Int($0.rounded()))" })
            StatTile(label: "Day Streak", value: "\(model.streak)")
        }
    }

    private var weekChart: some View {
        VStack(alignment: .leading, spacing: 6) {
            Text("This Week").font(.caption.weight(.semibold)).foregroundStyle(.secondary)
            WeekChart(week: model.week, selection: $selectedDay)
                .frame(height: 64)
                .accessibilityLabel("Keys typed in the last seven days")
        }
    }

    @ViewBuilder private var notices: some View {
        if needsAccess {
            Notice(systemImage: "keyboard", tint: .orange,
                   title: model.permission.state == .needsRelaunch ? "Restart to finish setup" : "Keyboard access needed",
                   detail: "Catav needs Input Monitoring to type along with you.",
                   action: model.permission.state == .needsRelaunch ? "Restart" : "Allow…") {
                if model.permission.state == .needsRelaunch { model.permission.relaunch() } else { model.permission.request() }
            }
        }
        if model.secureInputOn {
            Notice(systemImage: "lock.fill", tint: .secondary,
                   title: "Not looking",
                   detail: model.secureInputApp.map { "Secure input is on in \($0)." } ?? "Secure input is on.",
                   action: nil, perform: nil)
        }
    }
}

// MARK: - Components

private struct WeekChart: View {
    let week: [DayStats]
    @Binding var selection: String?
    @Environment(\.colorScheme) private var scheme

    var body: some View {
        let todayKey = Format.todayKey()
        let todayLabel = Format.weekday(todayKey)
        Chart(week, id: \.day) { d in
            BarMark(x: .value("Day", Format.weekday(d.day)), y: .value("Keys", max(d.keys, 0)), width: .ratio(0.55))
                .foregroundStyle(d.day == todayKey ? Color.catavGoldFill : Color.primary.opacity(scheme == .dark ? 0.28 : 0.22))
                .clipShape(RoundedRectangle(cornerRadius: 3, style: .continuous))
                .annotation(position: .top, overflowResolution: .init(x: .fit(to: .chart), y: .disabled)) {
                    if selection == Format.weekday(d.day) {
                        Text("\(Format.weekday(d.day)) · \(Format.count(d.keys)) keys")
                            .font(.caption2.weight(.medium))
                            .monospacedDigit()
                            .padding(.horizontal, 6)
                            .padding(.vertical, 3)
                            .background(.regularMaterial, in: Capsule())
                    }
                }
        }
        .chartXSelection(value: $selection)
        .chartYAxis(.hidden)
        .chartXAxis {
            AxisMarks { value in
                let isToday = value.as(String.self) == todayLabel
                AxisValueLabel()
                    .font(.caption2.weight(isToday ? .semibold : .regular))
                    .foregroundStyle(isToday ? Color.primary : Color.secondary)
            }
        }
    }
}

private struct StatTile: View {
    let label: LocalizedStringKey
    let value: String
    var detail: String?

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            HStack(spacing: 4) {
                Text(label).font(.caption).foregroundStyle(.secondary).lineLimit(1)
                Spacer(minLength: 0)
                if let detail { Text(detail).font(.caption2).foregroundStyle(.tertiary).monospacedDigit().lineLimit(1) }
            }
            Text(value)
                .font(.system(.title2, design: .rounded).weight(.semibold))
                .monospacedDigit()
                .lineLimit(1)
                .minimumScaleFactor(0.7)
                .contentTransition(.numericText())
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.horizontal, 10)
        .padding(.vertical, 8)
        .background(.quinary, in: RoundedRectangle(cornerRadius: 10, style: .continuous))
        .accessibilityElement(children: .combine)
    }
}

private struct RecapCard: View {
    let recap: WeeklyRecap

    var body: some View {
        let change = recap.previousWeekKeys > 0
            ? Double(recap.keys - recap.previousWeekKeys) / Double(recap.previousWeekKeys) : nil
        HStack(alignment: .top, spacing: 10) {
            Image(systemName: "sparkles").foregroundStyle(Color.catavGold).font(.body.weight(.semibold))
            VStack(alignment: .leading, spacing: 2) {
                Text("Last week").font(.subheadline.weight(.semibold))
                Text("\(Format.count(recap.keys)) keys\(change.map { String(format: " · %@%.0f%%", $0 >= 0 ? "+" : "−", abs($0 * 100)) } ?? "")\(recap.averageWPM.map { " · \(Int($0.rounded())) wpm" } ?? "")")
                    .font(.caption).foregroundStyle(.secondary).monospacedDigit()
            }
            Spacer(minLength: 0)
        }
        .padding(10)
        .background(.quinary, in: RoundedRectangle(cornerRadius: 10, style: .continuous))
    }
}

private struct Notice: View {
    let systemImage: String
    let tint: Color
    let title: LocalizedStringKey
    let detail: String
    let action: LocalizedStringKey?
    let perform: (() -> Void)?

    var body: some View {
        HStack(alignment: .center, spacing: 10) {
            Image(systemName: systemImage).foregroundStyle(tint).font(.system(size: 15)).frame(width: 20)
            VStack(alignment: .leading, spacing: 1) {
                Text(title).font(.subheadline.weight(.semibold))
                Text(detail).font(.caption).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
            }
            Spacer(minLength: 4)
            if let action, let perform {
                Button(action, action: perform).controlSize(.small).buttonStyle(.borderedProminent)
            }
        }
        .padding(10)
        .background(.quinary, in: RoundedRectangle(cornerRadius: 10, style: .continuous))
    }
}

/// A row that behaves like a native menu item: full-width highlight on hover, 24 pt tall.
struct MenuRow: View {
    let title: LocalizedStringKey
    let systemImage: String
    var shortcut: String?
    let action: () -> Void
    @State private var hovering = false
    @Environment(\.isEnabled) private var isEnabled

    init(title: LocalizedStringKey, systemImage: String, shortcut: String? = nil, action: @escaping () -> Void) {
        self.title = title
        self.systemImage = systemImage
        self.shortcut = shortcut
        self.action = action
    }

    var body: some View {
        Button(action: action) {
            HStack(spacing: 8) {
                Image(systemName: systemImage).font(.system(size: 14)).frame(width: 20)
                    .foregroundStyle(hovering ? .white : .secondary)
                Text(title)
                Spacer()
                if let shortcut { Text(shortcut).foregroundStyle(hovering ? .white.opacity(0.8) : .secondary) }
            }
            .padding(.horizontal, 8)
            .padding(.vertical, 3)
            .frame(minHeight: 24)
            .contentShape(Rectangle())
            .foregroundStyle(hovering ? .white : .primary)
            .background(hovering && isEnabled ? Color.accentColor : .clear, in: RoundedRectangle(cornerRadius: 6, style: .continuous))
        }
        .buttonStyle(.plain)
        .onHover { hovering = $0 && isEnabled }
    }
}

private struct ToggleRow: View {
    let title: LocalizedStringKey
    let systemImage: String
    @Binding var isOn: Bool

    var body: some View {
        HStack(spacing: 8) {
            Image(systemName: systemImage).font(.system(size: 14)).frame(width: 20).foregroundStyle(.secondary)
            Text(title)
            Spacer()
            Toggle(title, isOn: $isOn).labelsHidden().toggleStyle(.switch).controlSize(.mini)
        }
        .padding(.horizontal, 8)
        .padding(.vertical, 3)
        .frame(minHeight: 24)
    }
}
