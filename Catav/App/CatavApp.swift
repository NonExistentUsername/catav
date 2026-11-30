import SwiftUI

@main
struct CatavApp: App {
    var body: some Scene {
        MenuBarExtra("Catav", systemImage: "cat") {
            Button("Quit Catav") { NSApplication.shared.terminate(nil) }
        }
    }
}
