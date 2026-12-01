import CatKit
import SwiftUI

/// A live cat for Settings and onboarding. Types `demoText` on a loop and watches the pointer.
struct CatPreview: NSViewRepresentable {
    var theme: CatTheme
    var demoText: String? = "hello there"
    var action: IdleAction?

    func makeNSView(context: Context) -> CatView {
        let v = CatView(geometry: .make(LayoutLabels.physicalLayout()), theme: AppArt.resolve(theme), config: BrainConfig(),
                        clock: .live, art: AppArt.library)
        if let source = LayoutLabels.current() { v.labels = LayoutLabels.labels(for: source, geometry: v.geometry) }
        v.demoText = demoText
        var c = BrainConfig()
        c.sleepDelay = 15 * 60
        v.config = c
        if let action { v.play(action) }
        return v
    }

    func updateNSView(_ v: CatView, context: Context) {
        let t = AppArt.resolve(theme)
        if v.theme != t { v.theme = t }
        if v.demoText != demoText { v.demoText = demoText }
    }

    func sizeThatFits(_ proposal: ProposedViewSize, nsView: CatView, context: Context) -> CGSize? {
        let w = proposal.width ?? 240
        return CGSize(width: w, height: w * 172 / 200)
    }
}

/// Soft backdrop that keeps a black cat readable in both appearances.
struct PreviewStage<Content: View>: View {
    @ViewBuilder var content: Content
    @Environment(\.colorScheme) private var scheme

    var body: some View {
        content
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .background {
                RoundedRectangle(cornerRadius: 16, style: .continuous)
                    .fill(LinearGradient(colors: scheme == .dark
                        ? [Color(red: 0.20, green: 0.22, blue: 0.33), Color(red: 0.29, green: 0.22, blue: 0.33)]
                        : [Color(red: 0.84, green: 0.88, blue: 0.98), Color(red: 0.96, green: 0.88, blue: 0.90)],
                        startPoint: .topLeading, endPoint: .bottomTrailing))
            }
            .clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
            .overlay {
                RoundedRectangle(cornerRadius: 16, style: .continuous).strokeBorder(.separator, lineWidth: 0.5)
            }
    }
}
