import CatKit
import SwiftUI

struct OnboardingView: View {
    let model: AppModel
    var finish: () -> Void
    @State var step = 0
    private let steps = 4

    var body: some View {
        VStack(spacing: 0) {
            ZStack {
                switch step {
                case 0: HelloStep(theme: AppArt.resolve(model.settings.theme))
                case 1: AccessStep(permission: model.permission, advance: next)
                case 2: SizeStep(settings: model.settings)
                default: TipsStep(theme: AppArt.resolve(model.settings.theme))
                }
            }
            .id(step)
            .transition(.asymmetric(insertion: .opacity.combined(with: .offset(x: 24)),
                                    removal: .opacity.combined(with: .offset(x: -24))))
            .frame(maxWidth: .infinity, maxHeight: .infinity)

            footer
        }
        .frame(width: 560, height: 500)
        .animation(.smooth(duration: 0.35), value: step)
    }

    private var footer: some View {
        HStack(spacing: 10) {
            HStack(spacing: 7) {
                ForEach(0..<steps, id: \.self) { i in
                    Capsule()
                        .fill(i == step ? Color.primary : Color.primary.opacity(0.18))
                        .frame(width: i == step ? 16 : 7, height: 7)
                }
            }
            .animation(.smooth, value: step)
            .accessibilityElement()
            .accessibilityLabel("Step \(step + 1) of \(steps)")
            Spacer()
            if step > 0, step != 1 || model.permission.state == .granted {
                Button("Back") { step -= 1 }
                    .controlSize(.large)
            }
            if step == 1 {
                accessButtons
            } else {
                Button(step == steps - 1 ? "Start" : "Continue") { next() }
                    .controlSize(.large)
                    .buttonStyle(.borderedProminent)
                    .keyboardShortcut(.defaultAction)
            }
        }
        .padding(.horizontal, 28)
        .padding(.vertical, 20)
    }

    /// On the permission step the primary action is granting access, never skipping it.
    @ViewBuilder private var accessButtons: some View {
        switch model.permission.state {
        case .granted:
            Button("Continue") { next() }
                .controlSize(.large)
                .buttonStyle(.borderedProminent)
                .keyboardShortcut(.defaultAction)
        case .needsRelaunch:
            Button("Not Now") { next() }.controlSize(.large).buttonStyle(.bordered)
            Button("Restart Catav") { model.permission.relaunch() }
                .controlSize(.large)
                .buttonStyle(.borderedProminent)
                .keyboardShortcut(.defaultAction)
        case .denied:
            Button("Not Now") { next() }.controlSize(.large).buttonStyle(.bordered)
            Button("Allow Keyboard Access…") { model.permission.request() }
                .controlSize(.large)
                .buttonStyle(.borderedProminent)
                .keyboardShortcut(.defaultAction)
        }
    }

    private func next() {
        if step < steps - 1 { step += 1 } else { finish() }
    }
}

private struct StepLayout<Hero: View, Extra: View>: View {
    let title: LocalizedStringKey
    let message: LocalizedStringKey
    @ViewBuilder var hero: Hero
    @ViewBuilder var extra: Extra

    var body: some View {
        VStack(spacing: 20) {
            hero
                .padding(.bottom, 4)
            VStack(spacing: 8) {
                Text(title)
                    .font(.system(.title, design: .rounded).weight(.bold))
                    .multilineTextAlignment(.center)
                Text(message)
                    .font(.body)
                    .foregroundStyle(.secondary)
                    .multilineTextAlignment(.center)
                    .fixedSize(horizontal: false, vertical: true)
                    .frame(maxWidth: 420)
            }
            extra
        }
        .padding(.horizontal, 40)
        .padding(.top, 18)
        .frame(maxHeight: .infinity, alignment: .center)
    }
}

extension StepLayout where Extra == EmptyView {
    init(title: LocalizedStringKey, message: LocalizedStringKey, @ViewBuilder hero: () -> Hero) {
        self.init(title: title, message: message, hero: hero, extra: { EmptyView() })
    }
}

private struct Stage: View {
    let theme: CatTheme
    var demoText: String? = nil
    var action: IdleAction? = nil
    var width: CGFloat = 420, height: CGFloat = 230, catWidth: CGFloat = 248

    var body: some View {
        PreviewStage {
            CatPreview(theme: theme, demoText: demoText, action: action)
                .frame(width: catWidth, height: catWidth * 172 / 200)
        }
        .frame(width: width, height: height)
    }
}

private struct HelloStep: View {
    let theme: CatTheme
    var body: some View {
        StepLayout(title: "Meet your desk cat",
                   message: "A little cat that lives in the corner of your screen and types along with you — the exact keys you press.") {
            Stage(theme: theme, action: .wave)
        }
    }
}

private struct AccessStep: View {
    let permission: PermissionManager
    var advance: () -> Void

    var body: some View {
        StepLayout(title: permission.state == .granted ? "All set — the cat can see your keys" : "Let the cat see your keys",
                   message: "To press the same keys as you, Catav needs Input Monitoring. macOS will ask you to allow it in System Settings.") {
            Image(systemName: permission.state == .granted ? "checkmark.seal.fill" : "keyboard.badge.eye")
                .font(.system(size: 56, weight: .regular))
                .symbolRenderingMode(.hierarchical)
                .foregroundStyle(permission.state == .granted ? Color.green : Color.catavGold)
                .contentTransition(.symbolEffect(.replace))
                .frame(height: 70)
        } extra: {
            VStack(alignment: .leading, spacing: 10) {
                Promise(symbol: "hand.raised.fill", text: "Keys are only used to move the paws, in the moment.")
                Promise(symbol: "externaldrive.badge.xmark", text: "Nothing you type is ever saved or sent anywhere.")
                Promise(symbol: "eye.slash.fill", text: "In password fields the cat covers its eyes.")
            }
            .padding(16)
            .frame(maxWidth: 420, alignment: .leading)
            .background(.quinary, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
            .task(id: permission.state) {
                guard permission.state == .granted else { return }
                try? await Task.sleep(for: .seconds(1.1))
                advance()
            }
        }
    }
}

private struct Promise: View {
    let symbol: String
    let text: LocalizedStringKey
    var body: some View {
        HStack(spacing: 12) {
            Image(systemName: symbol).foregroundStyle(Color.catavGold).frame(width: 20)
            Text(text).font(.callout)
        }
    }
}

private struct SizeStep: View {
    @Bindable var settings: AppSettings
    var body: some View {
        StepLayout(title: "Pick a size", message: "You can change this any time in Settings.") {
            PreviewStage {
                CatPreview(theme: settings.theme, demoText: "hi")
                    .frame(width: min(settings.size.width * 1.25, 248), height: min(settings.size.width * 1.25, 248) * 172 / 200)
                    .animation(.smooth, value: settings.size)
            }
            .frame(width: 420, height: 230)
        } extra: {
            Picker("Size", selection: $settings.size) {
                ForEach(CatSize.allCases) { Text($0.title).tag($0) }
            }
            .pickerStyle(.segmented)
            .labelsHidden()
            .frame(width: 280)
        }
    }
}

private struct TipsStep: View {
    let theme: CatTheme
    var body: some View {
        StepLayout(title: "You're all set",
                   message: "The cat is in the bottom-right corner. It naps when you step away and wakes up when you're back.") {
            Stage(theme: theme, action: .slowBlink, width: 420, height: 170, catWidth: 176)
        } extra: {
            HStack(spacing: 12) {
                Tip(symbol: "option", title: "Hold ⌥ and drag", detail: "to move the cat.")
                Tip(symbol: "hand.wave.fill", title: "Stroke its head", detail: "to pet it.")
                Tip(symbol: "menubar.rectangle", title: "Menu bar", detail: "stats, naps, settings.")
            }
        }
    }
}

private struct Tip: View {
    let symbol: String
    let title: LocalizedStringKey
    let detail: LocalizedStringKey
    var body: some View {
        VStack(spacing: 4) {
            Image(systemName: symbol)
                .font(.system(size: 20, weight: .medium))
                .foregroundStyle(Color.catavGold)
                .frame(height: 24)
            Text(title).font(.subheadline.weight(.semibold))
            Text(detail).font(.caption).foregroundStyle(.secondary).multilineTextAlignment(.center)
        }
        .padding(12)
        .frame(width: 150, height: 96)
        .background(.quinary, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
    }
}
