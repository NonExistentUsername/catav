import Foundation
import ObjectiveC

/// Reads this Mac's keyboard backlight level through CoreBrightness's `KeyboardBrightnessClient`,
/// a private framework, loaded dynamically: if anything is missing (another macOS, a Mac without a
/// backlit keyboard) it reports nil, and never crashes. It only reads; it never changes the backlight.
@MainActor
final class KeyboardBacklightReader {
    private typealias FloatForID = @convention(c) (AnyObject, Selector, UInt64) -> Float
    private typealias BoolForID = @convention(c) (AnyObject, Selector, UInt64) -> Bool

    private var client: NSObject?
    private var keyboard: UInt64?
    private var loaded = false

    /// 0 … 1; 0 while macOS has dimmed it for inactivity or switched it off (bright light, lid);
    /// nil when there's no level to read.
    func level() -> Double? {
        load()
        guard let client, let keyboard,
              let brightness = float("brightnessForKeyboard:", client, keyboard) else { return nil }
        if bool("isBacklightDimmedOnKeyboard:", client, keyboard) == true
            || bool("isBacklightSuppressedOnKeyboard:", client, keyboard) == true { return 0 }
        guard brightness.isFinite else { return nil }
        return Double(min(max(brightness, 0), 1))
    }

    private func load() {
        guard !loaded else { return }
        loaded = true
        guard dlopen("/System/Library/PrivateFrameworks/CoreBrightness.framework/CoreBrightness", RTLD_LAZY) != nil,
              let type = NSClassFromString("KeyboardBrightnessClient") as? NSObject.Type else { return }
        let c = type.init()
        let idsSelector = NSSelectorFromString("copyKeyboardBacklightIDs")
        guard c.responds(to: idsSelector),
              let ids = c.perform(idsSelector)?.takeRetainedValue() as? [NSNumber], !ids.isEmpty else { return }
        // The built-in keyboard if it says so, else the first one.
        let builtIn = ids.first { bool("isKeyboardBuiltIn:", c, $0.uint64Value) == true }
        client = c
        keyboard = (builtIn ?? ids[0]).uint64Value
    }

    /// Calls a `(UInt64) -> Float` method by name, if the object has it.
    private func float(_ name: String, _ target: NSObject, _ id: UInt64) -> Float? {
        let selector = NSSelectorFromString(name)
        guard target.responds(to: selector), let imp = target.method(for: selector) else { return nil }
        return unsafeBitCast(imp, to: FloatForID.self)(target, selector, id)
    }

    /// Calls a `(UInt64) -> BOOL` method by name, if the object has it.
    private func bool(_ name: String, _ target: NSObject, _ id: UInt64) -> Bool? {
        let selector = NSSelectorFromString(name)
        guard target.responds(to: selector), let imp = target.method(for: selector) else { return nil }
        return unsafeBitCast(imp, to: BoolForID.self)(target, selector, id)
    }
}
