import CoreAudio
import Foundation
import MacShell

/// Notices headphones: listens (no polling) for changes to the Mac's default sound output and its
/// data source, and reduces the device's kind and name to yes or no (`HeadphonesDetection`). Only
/// the answer leaves this class; device names are never kept or sent.
@MainActor
final class HeadphonesSensor {
    private let onChange: (Bool) -> Void
    private var last: Bool?
    private var device = AudioObjectID(kAudioObjectUnknown)
    private var sourceListener: AudioObjectPropertyListenerBlock?

    private static let headphonesSource: UInt32 = 0x6864_706E   // 'hdpn'

    init(onChange: @escaping (Bool) -> Void) {
        self.onChange = onChange
        var address = Self.address(kAudioHardwarePropertyDefaultOutputDevice, kAudioObjectPropertyScopeGlobal)
        AudioObjectAddPropertyListenerBlock(AudioObjectID(kAudioObjectSystemObject), &address, .main) { [weak self] _, _ in
            MainActor.assumeIsolated { self?.outputDeviceChanged() }
        }
        outputDeviceChanged()
    }

    /// Follows the default output to its new device (moving the data-source listener), then reports.
    private func outputDeviceChanged() {
        var source = Self.address(kAudioDevicePropertyDataSource, kAudioDevicePropertyScopeOutput)
        if let block = sourceListener, device != kAudioObjectUnknown {
            AudioObjectRemovePropertyListenerBlock(device, &source, .main, block)
            sourceListener = nil
        }
        device = Self.defaultOutputDevice()
        if device != kAudioObjectUnknown, AudioObjectHasProperty(device, &source) {
            let block: AudioObjectPropertyListenerBlock = { [weak self] _, _ in MainActor.assumeIsolated { self?.report() } }
            if AudioObjectAddPropertyListenerBlock(device, &source, .main, block) == noErr { sourceListener = block }
        }
        report()
    }

    /// Sends the answer at start and whenever it changes.
    private func report() {
        let on = device != kAudioObjectUnknown && HeadphonesDetection.isHeadphones(
            transport: Self.transport(device),
            dataSourceIsHeadphones: Self.uint32(device, kAudioDevicePropertyDataSource, kAudioDevicePropertyScopeOutput) == Self.headphonesSource,
            name: Self.name(device))
        guard on != last else { return }
        last = on
        onChange(on)
    }

    // MARK: - CoreAudio reads

    private static func address(_ selector: AudioObjectPropertySelector, _ scope: AudioObjectPropertyScope) -> AudioObjectPropertyAddress {
        AudioObjectPropertyAddress(mSelector: selector, mScope: scope, mElement: kAudioObjectPropertyElementMain)
    }

    private static func defaultOutputDevice() -> AudioObjectID {
        var id = AudioObjectID(kAudioObjectUnknown)
        var size = UInt32(MemoryLayout<AudioObjectID>.size)
        var a = address(kAudioHardwarePropertyDefaultOutputDevice, kAudioObjectPropertyScopeGlobal)
        let status = AudioObjectGetPropertyData(AudioObjectID(kAudioObjectSystemObject), &a, 0, nil, &size, &id)
        return status == noErr ? id : AudioObjectID(kAudioObjectUnknown)
    }

    private static func uint32(_ device: AudioObjectID, _ selector: AudioObjectPropertySelector,
                               _ scope: AudioObjectPropertyScope) -> UInt32? {
        var a = address(selector, scope)
        guard AudioObjectHasProperty(device, &a) else { return nil }
        var value: UInt32 = 0
        var size = UInt32(MemoryLayout<UInt32>.size)
        return AudioObjectGetPropertyData(device, &a, 0, nil, &size, &value) == noErr ? value : nil
    }

    private static func transport(_ device: AudioObjectID) -> HeadphonesDetection.Transport {
        switch uint32(device, kAudioDevicePropertyTransportType, kAudioObjectPropertyScopeGlobal) {
        case kAudioDeviceTransportTypeBuiltIn: .builtIn
        case kAudioDeviceTransportTypeBluetooth, kAudioDeviceTransportTypeBluetoothLE: .bluetooth
        case kAudioDeviceTransportTypeUSB: .usb
        default: .other
        }
    }

    private static func name(_ device: AudioObjectID) -> String {
        var a = address(kAudioObjectPropertyName, kAudioObjectPropertyScopeGlobal)
        var name: Unmanaged<CFString>?
        var size = UInt32(MemoryLayout<Unmanaged<CFString>?>.size)
        guard AudioObjectGetPropertyData(device, &a, 0, nil, &size, &name) == noErr, let cf = name?.takeRetainedValue() else { return "" }
        return cf as String
    }
}
