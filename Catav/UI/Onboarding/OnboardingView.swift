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
                case 0: HelloStep(theme: model.settings.theme)
                case 1: AccessStep(permission: model.permission, advance: next)
                case 2: SizeStep(settings: model.settings)
                default: TipsStep()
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
        HStack {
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
            if step > 0 {
                Button("Back") { step -= 1 }
                    .controlSize(.large)
            }
            Button(step == steps - 1 ? "Start" : (step == 1 && model.permission.state != .granted ? "Not Now" : "Continue")) {
                next()
            }
            .controlSize(.large)
            .buttonStyle(.borderedProminent)
            .keyboardShortcut(.defaultAction)
        }
        .padding(.horizontal, 28)
        .padding(.vertical, 20)
    }

    private func next() {
        if step < steps - 1 { step += 1 } else { finish() }
    }
}

private struct StepLayout<Hero: View>: View {
    let title: LocalizedStringKey
    let message: LocalizedStringKey
    @ViewBuilder var hero: Hero

    var body: some View {
        VStack(spacing: 18) {
            hero
            VStack(spacing: 8) {
                Text(title)
                    .font(.system(.title, design: .rounded).weight(.bold))
                    .multilineTextAlignment(.center)
                Text(message)
                    .font(.body)
                    .foregroundStyle(.secondary)
                    .multilineTextAlignment(.center)
                    .fixedSize(horizontal: false, vertical: true)
                    .frame(maxWidth: 400)
            }
        }
        .padding(.top, 34)
        .padding(.horizontal, 40)
        .frame(maxHeight: .infinity, alignment: .top)
    }
}

private struct HelloStep: View {
    let theme: CatTheme
    var body: some View {
        StepLayout(title: "Meet your desk cat",
                   message: "A little cat that lives in the corner of your screen and types along with you — the exact keys you press.") {
            PreviewStage {
                CatPreview(theme: theme, demoText: nil, action: .wave)
                    .frame(width: 250, height: 250 * 172 / 200)
            }
            .frame(width: 380)
        }
    }
}

private struct AccessStep: View {
    let permission: PermissionManager
    var advance: () -> Void

    var body: some View {
        StepLayout(title: "Let the cat see your keys",
                   message: "To press the same keys as you, Catav needs Input Monitoring. macOS will ask you to allow it in System Settings.") {
            Image(systemName: permission.state == .granted ? "checkmark.seal.fill" : "keyboard.badge.eye")
                .font(.system(size: 52, weight: .regular))
                .symbolRenderingMode(.hierarchical)
                .foregroundStyle(permission.state == .granted ? Color.green : Color.catavGold)
                .contentTransition(.symbolEffect(.replace))
                .frame(height: 74)
        }
        .overlay(alignment: .bottom) {
            VStack(spacing: 16) {
                VStack(alignment: .leading, spacing: 10) {
                    Promise(symbol: "hand.raised.fill", text: "Keys are only used to move the paws, in the moment.")
                    Promise(symbol: "externaldrive.badge.xmark", text: "Nothing you type is ever saved or sent anywhere.")
                    Promise(symbol: "eye.slash.fill", text: "In password fields the cat covers its eyes.")
                }
                .padding(16)
                .frame(maxWidth: 420)
                .background(.quinary, in: RoundedRectangle(cornerRadius: 14, style: .continuous))

                switch permission.state {
                case .granted:
                    Label("Access granted", systemImage: "checkmark.circle.fill")
                        .foregroundStyle(.green)
                        .font(.headline)
                        .task {
                            try? await Task.sleep(for: .seconds(0.9))
                            advance()
                        }
                case .needsRelaunch:
                    Button("Restart Catav to Finish") { permission.relaunch() }
                        .controlSize(.large)
                case .denied:
                    Button("Allow Keyboard Access…") { permission.request() }
                        .controlSize(.large)
                }
            }
            .padding(.bottom, 10)
        }
    }
}

private struct Promise: View {
    let symbol: String
    let text: LocalizedStringKey
    var body: some View {
        HStack(spacing: 12) {
            Image(systemName: symbol).foregroundStyle(.secondary).frame(width: 20)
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
                    .frame(width: settings.size.width * 1.15, height: settings.size.width * 1.15 * 172 / 200)
                    .frame(height: 240 * 1.15 * 172 / 200)
                    .animation(.smooth, value: settings.size)
            }
            .frame(width: 380)
        }
        .overlay(alignment: .bottom) {
            Picker("Size", selection: $settings.size) {
                ForEach(CatSize.allCases) { Text($0.title).tag($0) }
            }
            .pickerStyle(.segmented)
            .labelsHidden()
            .frame(width: 280)
            .padding(.bottom, 26)
        }
    }
}

private struct TipsStep: View {
    var body: some View {
        StepLayout(title: "You're all set", message: "The cat is in the bottom-right corner. It falls asleep when you step away and wakes up when you're back.") {
            HStack(spacing: 14) {
                Tip(symbol: "option", title: "Hold ⌥ and drag", detail: "to move the cat anywhere.")
                Tip(symbol: "hand.wave.fill", title: "Stroke its head", detail: "with the pointer to pet it.")
                Tip(symbol: "menubar.rectangle", title: "Menu bar", detail: "for stats, naps and settings.")
            }
            .padding(.top, 6)
        }
    }
}

private struct Tip: View {
    let symbol: String
    let title: LocalizedStringKey
    let detail: LocalizedStringKey
    var body: some View {
        VStack(spacing: 8) {
            Image(systemName: symbol)
                .font(.system(size: 24, weight: .medium))
                .foregroundStyle(Color.catavGold)
                .frame(height: 30)
            Text(title).font(.headline)
            Text(detail).font(.callout).foregroundStyle(.secondary).multilineTextAlignment(.center)
        }
        .frame(width: 140, height: 140)
        .background(.quinary, in: RoundedRectangle(cornerRadius: 16, style: .continuous))
    }
}
