import Foundation

/// Decides "the Mac's sound goes to headphones" from the output device's kind and name.
public enum HeadphonesDetection {
    public enum Transport: Sendable { case builtIn, bluetooth, usb, other }

    /// Words in a USB device's name that mean it's worn.
    static let wornWords = ["headset", "headphone", "earphone", "earbud", "airpods"]

    /// Built-in: only the headphone jack. Bluetooth: always (a Bluetooth speaker counts too; telling
    /// them apart would need Bluetooth permission). USB: by name. Anything else (HDMI, AirPlay, …): no.
    public static func isHeadphones(transport: Transport, dataSourceIsHeadphones: Bool, name: String) -> Bool {
        switch transport {
        case .builtIn: dataSourceIsHeadphones
        case .bluetooth: true
        case .usb: wornWords.contains { name.lowercased().contains($0) }
        case .other: false
        }
    }
}
