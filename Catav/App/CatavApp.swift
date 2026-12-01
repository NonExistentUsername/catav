import SwiftUI

@main
struct CatavApp: App {
    @NSApplicationDelegateAdaptor(AppDelegate.self) private var appDelegate

    var body: some Scene {
        MenuBarExtra {
            MenuBarView(model: appDelegate.model)
        } label: {
            Image(nsImage: MenuBarIcon.make())
        }
        .menuBarExtraStyle(.window)

        Settings {
            Text("Settings")
                .frame(width: 400, height: 300)
        }
    }
}
