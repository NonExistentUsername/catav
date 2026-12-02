import Foundation

public extension PettingModule {
    var previews: [Preview] {
        [Preview(id: "stroke", title: String(localized: "Being stroked"),
                 when: String(localized: "Move the pointer back and forth over its head."),
                 steps: PreviewStep.strokes(from: 1, to: 7), length: 9, shows: [.mode(.petting)])]
    }
}
