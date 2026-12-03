import CoreAudio
import Foundation
import MacShell

/// Which apps are playing sound or using the microphone, from CoreAudio's per-process audio objects
/// (macOS 14+). Only their bundle identifiers are read, to match against the music and browser lists
/// (`AudioActivity.classify`); no audio is ever read, and nothing is kept.
@MainActor
final class AudioActivitySensor {
    private let own = Bundle.main.bundleIdentifier ?? ""

    func read() -> AudioActivity { AudioActivity.classify(processes(), own: own) }

    /// Every process with an audio object: its bundle identifier, and whether it's playing or recording.
    func processes() -> [(bundleID: String, output: Bool, input: Bool)] {
        var address = AudioObjectPropertyAddress(mSelector: kAudioHardwarePropertyProcessObjectList,
                                                 mScope: kAudioObjectPropertyScopeGlobal, mElement: kAudioObjectPropertyElementMain)
        let system = AudioObjectID(kAudioObjectSystemObject)
        var size: UInt32 = 0
        guard AudioObjectGetPropertyDataSize(system, &address, 0, nil, &size) == noErr, size > 0 else { return [] }
        var ids = [AudioObjectID](repeating: 0, count: Int(size) / MemoryLayout<AudioObjectID>.size)
        guard AudioObjectGetPropertyData(system, &address, 0, nil, &size, &ids) == noErr else { return [] }
        return ids.compactMap { id in
            guard let bundle = Self.string(id, kAudioProcessPropertyBundleID), !bundle.isEmpty else { return nil }
            return (bundle, Self.flag(id, kAudioProcessPropertyIsRunningOutput), Self.flag(id, kAudioProcessPropertyIsRunningInput))
        }
    }

    private static func flag(_ id: AudioObjectID, _ selector: AudioObjectPropertySelector) -> Bool {
        var address = AudioObjectPropertyAddress(mSelector: selector, mScope: kAudioObjectPropertyScopeGlobal,
                                                 mElement: kAudioObjectPropertyElementMain)
        var value: UInt32 = 0
        var size = UInt32(MemoryLayout<UInt32>.size)
        return AudioObjectGetPropertyData(id, &address, 0, nil, &size, &value) == noErr && value != 0
    }

    private static func string(_ id: AudioObjectID, _ selector: AudioObjectPropertySelector) -> String? {
        var address = AudioObjectPropertyAddress(mSelector: selector, mScope: kAudioObjectPropertyScopeGlobal,
                                                 mElement: kAudioObjectPropertyElementMain)
        var value: Unmanaged<CFString>?
        var size = UInt32(MemoryLayout<Unmanaged<CFString>?>.size)
        guard AudioObjectGetPropertyData(id, &address, 0, nil, &size, &value) == noErr, let v = value else { return nil }
        return v.takeRetainedValue() as String
    }
}
