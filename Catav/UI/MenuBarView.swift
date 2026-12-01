import CatKit
import Charts
import SwiftUI

/// The menu bar popover: today at a glance, the week, and the few controls people reach for.
struct MenuBarView: View {
    @Bindable var model: AppModel
    @Environment(\.openSettings) private var openSettings

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            header
            todayTiles
            weekChart
            if let recap = model.recap { RecapCard(recap: recap) }
            notices
            Divider().padding(.horizontal, -2)
            VStack(spacing: 2) {
                ToggleRow(title: "Show Cat", systemImage: "eye", isOn: Binding(
                    get: { model.settings.catVisible }, set: { model.setCatVisible($0) }))
                ToggleRow(title: "Pause Key Mirroring", systemImage: "keyboard.badge.ellipsis", isOn: Bindable(model.settings).mirroringPaused)
                MenuRow(title: "Nap Now", systemImage: "moon.zzz") { model.napNow() }
                    .disabled(!model.settings.catVisible)
            }
            Divider().padding(.horizontal, -2)
            VStack(spacing: 2) {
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
            Image(nsImage: MenuBarIcon.make(sleeping: model.catMood == .asleep))
                .renderingMode(.template)
                .foregroundStyle(.primary)
                .frame(width: 30, height: 30)
                .background(.quaternary, in: Circle())
            VStack(alignment: .leading, spacing: 1) {
                Text("Catav").font(.headline)
                Text(model.settings.catVisible ? model.catMood.statusText : String(localized: "Hidden"))
                    .font(.subheadline)
                    .foregroundStyle(.secondary)
                    .contentTransition(.opacity)
            }
            Spacer()
        }
    }

    private var todayTiles: some View {
        HStack(spacing: 8) {
            StatTile(value: Format.count(model.today.keys), label: "Keys today", systemImage: "keyboard")
            StatTile(value: Format.wpm(model.currentWPM ?? model.today.averageWPM), label: "Words / min", systemImage: "gauge.with.needle")
            StatTile(value: "\(model.streak)", label: model.streak == 1 ? "Day streak" : "Days streak", systemImage: "flame")
        }
    }

    private var weekChart: some View {
        VStack(alignment: .leading, spacing: 6) {
            Text("This Week").font(.caption.weight(.semibold)).foregroundStyle(.secondary)
            let todayKey = Format.todayKey()
            Chart(model.week, id: \.day) { d in
                BarMark(x: .value("Day", Format.weekday(d.day)), y: .value("Keys", max(d.keys, 0)), width: .ratio(0.55))
                    .foregroundStyle(d.day == todayKey ? Color.catavGold : Color.primary.opacity(0.16))
                    .clipShape(RoundedRectangle(cornerRadius: 3, style: .continuous))
            }
            .chartYAxis(.hidden)
            .chartXAxis {
                AxisMarks { _ in
                    AxisValueLabel().font(.caption2).foregroundStyle(Color.secondary)
                }
            }
            .frame(height: 62)
            .accessibilityLabel("Keys typed in the last seven days")
        }
    }

    @ViewBuilder private var notices: some View {
        if model.permission.state != .granted {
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

private struct StatTile: View {
    let value: String
    let label: LocalizedStringKey
    let systemImage: String

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            Image(systemName: systemImage)
                .font(.caption)
                .foregroundStyle(.secondary)
            Text(value)
                .font(.system(.title3, design: .rounded).weight(.semibold))
                .monospacedDigit()
                .lineLimit(1)
                .minimumScaleFactor(0.7)
                .contentTransition(.numericText())
            Text(label).font(.caption2).foregroundStyle(.secondary).lineLimit(1)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.horizontal, 10)
        .padding(.vertical, 9)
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

    init(systemImage: String, tint: Color, title: LocalizedStringKey, detail: String, action: LocalizedStringKey?, perform: (() -> Void)?) {
        self.systemImage = systemImage
        self.tint = tint
        self.title = title
        self.detail = detail
        self.action = action
        self.perform = perform
    }

    var body: some View {
        HStack(alignment: .center, spacing: 10) {
            Image(systemName: systemImage).foregroundStyle(tint).frame(width: 18)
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

/// A row that behaves like a native menu item: full-width highlight on hover.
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
                Image(systemName: systemImage).frame(width: 18).foregroundStyle(hovering ? .white : .secondary)
                Text(title)
                Spacer()
                if let shortcut { Text(shortcut).foregroundStyle(hovering ? .white.opacity(0.8) : .secondary) }
            }
            .padding(.horizontal, 8)
            .padding(.vertical, 5)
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
            Image(systemName: systemImage).frame(width: 18).foregroundStyle(.secondary)
            Text(title)
            Spacer()
            Toggle(title, isOn: $isOn).labelsHidden().toggleStyle(.switch).controlSize(.mini)
        }
        .padding(.horizontal, 8)
        .padding(.vertical, 4)
    }
}
