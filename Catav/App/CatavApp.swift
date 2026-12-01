import SwiftUI

@main
struct CatavApp: App {
    @NSApplicationDelegateAdaptor(AppDelegate.self) private var appDelegate

    var body: some Scene {
        MenuBarExtra("Catav", systemImage: "cat") {
            Button("Show or Hide Cat") { appDelegate.model.toggleCat() }
            Button("Nap Now") { appDelegate.model.napNow() }
            Divider()
            Button("Quit Catav") { NSApplication.shared.terminate(nil) }
        }
    }
}
