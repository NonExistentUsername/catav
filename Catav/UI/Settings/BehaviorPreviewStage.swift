import MacShell
import SwiftUI

/// A feature's preview, open inside its section in Settings › Behavior: a cat of the person's own
/// that plays one of the feature's scenes. Built from the module's `previews` alone.
struct BehaviorPreviewStage: View {
    let module: any BehaviorModule
    @Bindable var settings: AppSettings
    let onClose: () -> Void
    @State private var scene: String
    /// Bumped by ↻: a new player for the same scene.
    @State private var run = 0

    init(module: any BehaviorModule, settings: AppSettings, onClose: @escaping () -> Void) {
        self.module = module
        self.settings = settings
        self.onClose = onClose
        _scene = State(initialValue: module.previews.first?.id ?? "")
    }

    private var preview: BehaviorPreview? { module.previews.first { $0.id == scene } ?? module.previews.first }

    /// The person's look, with Increase Contrast from the system, as the desktop cat has it.
    private var theme: CatTheme {
        var t = settings.theme
        t.increaseContrast = NSWorkspace.shared.accessibilityDisplayShouldIncreaseContrast
        return t
    }

    var body: some View {
        if let preview {
            VStack(alignment: .leading, spacing: 8) {
                PreviewStage {
                    PreviewCatView(preview: preview, module: module.id, options: settings.modules, theme: theme)
                        .frame(width: 320, height: 320 * 172 / 200)
                        .id("\(preview.id)-\(run)")
                }
                .frame(height: 320 * 172 / 200 + 16)
                HStack(spacing: 12) {
                    scenePicker
                    Spacer()
                    Button { run += 1 } label: { Image(systemName: "arrow.counterclockwise") }
                        .buttonStyle(.borderless)
                        .help("Replay")
                        .accessibilityLabel("Replay")
                    Button(action: onClose) { Image(systemName: "xmark") }
                        .buttonStyle(.borderless)
                        .help("Close preview")
                        .accessibilityLabel("Close preview")
                }
                Text(preview.when).font(.caption).foregroundStyle(.secondary)
            }
            .padding(.vertical, 4)
        }
    }

    /// A segmented control for a few scenes, a menu for more; just the title for one.
    @ViewBuilder private var scenePicker: some View {
        let picker = Picker("Scene", selection: $scene) {
            ForEach(module.previews) { Text($0.title).tag($0.id) }
        }
        .labelsHidden()
        .fixedSize()
        switch module.previews.count {
        case 1: Text(preview?.title ?? "").font(.callout.weight(.medium))
        case 2...4: picker.pickerStyle(.segmented)
        default: picker.pickerStyle(.menu)
        }
    }
}

/// The sandboxed cat itself: a `PreviewPlayer`'s live view. Options and the look reach it as values,
/// so a change made in Settings while it plays applies at once, without restarting the scene. A
/// scene the core can't play shows nothing on the stage.
struct PreviewCatView: NSViewRepresentable {
    let preview: BehaviorPreview
    let module: ModuleID
    let options: ModuleSettings
    let theme: CatTheme

    @MainActor final class Coordinator {
        var player: PreviewPlayer?
        var options = ModuleSettings()
        /// Only for petting: the preview's own purr, alive only while the stage is open.
        var purr: PurrSynth?
        var purring = false

        func updatePurr() {
            guard let purr else { return }
            purr.volume = Float(options[PettingModule.purrVolume])
            if purring, options[PettingModule.purr] { purr.start() } else { purr.stop() }
        }
    }

    func makeCoordinator() -> Coordinator { Coordinator() }

    func makeNSView(context: Context) -> NSView {
        guard let player = PreviewPlayer(preview, of: module, options: options, theme: theme,
                                         geometry: .make(LayoutLabels.physicalLayout()),
                                         reduceMotion: NSWorkspace.shared.accessibilityDisplayShouldReduceMotion)
        else { return NSView() }   // the stage's backdrop alone
        let v = player.view
        if let source = LayoutLabels.current() { v.labels = LayoutLabels.labels(for: source, geometry: v.geometry) }
        player.start()
        let c = context.coordinator
        c.player = player
        c.options = options
        if module == .petting {
            c.purr = PurrSynth()
            v.onPurrChanged = { [weak c] (on: Bool) in
                c?.purring = on
                c?.updatePurr()
            }
        }
        return v
    }

    func updateNSView(_ view: NSView, context: Context) {
        guard let v = view as? CatView else { return }
        let c = context.coordinator
        if c.options != options {
            c.options = options
            c.player?.setOptions(options)
            c.updatePurr()
        }
        if v.theme != theme { v.theme = theme }
    }

    static func dismantleNSView(_ v: NSView, coordinator: Coordinator) {
        (v as? CatView)?.onPurrChanged = nil
        coordinator.purr?.stop()
        coordinator.purr = nil
        coordinator.player = nil
    }

    func sizeThatFits(_ proposal: ProposedViewSize, nsView: NSView, context: Context) -> CGSize? {
        let w = proposal.width ?? 320
        return CGSize(width: w, height: w * 172 / 200)
    }
}
