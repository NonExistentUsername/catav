import Foundation
import ObjectiveC

/// Reads this Mac's keyboard backlight level through CoreBrightness's `KeyboardBrightnessClient`,
/// a private framework, loaded dynamically. Every method is checked by name *and* type signature
/// before it's called, so a macOS that changes them gets "no level" instead of a crash. If anything is
/// missing (another macOS, a Mac without a backlit keyboard, no keyboard listed yet) it reports nil,
/// and tries loading again a minute later. It only reads; it never changes the backlight.
@MainActor
final class KeyboardBacklightReader {
    /// `- (float)…:(unsigned long long)` and `- (BOOL)…:(unsigned long long)`; BOOL is `signed char`
    /// on Intel, so it's read as `ObjCBool`.
    private typealias FloatForID = @convention(c) (AnyObject, Selector, UInt64) -> Float
    private typealias BoolForID = @convention(c) (AnyObject, Selector, UInt64) -> ObjCBool

    private var client: NSObject?
    private var keyboard: UInt64?
    private var nextLoad: Date = .distantPast

    /// 0 … 1; 0 while macOS has dimmed it for inactivity or switched it off (bright light, lid);
    /// nil when there's no level to read.
    func level() -> Double? {
        load()
        guard let client, let keyboard,
              let brightness = float("brightnessForKeyboard:", client, keyboard), brightness.isFinite else { return nil }
        if bool("isBacklightDimmedOnKeyboard:", client, keyboard) == true
            || bool("isBacklightSuppressedOnKeyboard:", client, keyboard) == true { return 0 }
        return Double(min(max(brightness, 0), 1))
    }

    private func load() {
        guard client == nil, Date() >= nextLoad else { return }
        nextLoad = Date().addingTimeInterval(60)
        guard dlopen("/System/Library/PrivateFrameworks/CoreBrightness.framework/CoreBrightness", RTLD_LAZY) != nil,
              let type = NSClassFromString("KeyboardBrightnessClient") as? NSObject.Type else { return }
        let c = type.init()
        let idsSelector = NSSelectorFromString("copyKeyboardBacklightIDs")
        // `- (NSArray *)copyKeyboardBacklightIDs`, returned retained (a "copy" method).
        guard Self.signature(c, idsSelector, returns: ["@"], argument: nil),
              let ids = c.perform(idsSelector)?.takeRetainedValue() as? [NSNumber], !ids.isEmpty else { return }
        // The built-in keyboard if it says so, else the first one.
        let builtIn = ids.first { bool("isKeyboardBuiltIn:", c, $0.uint64Value) == true }
        client = c
        keyboard = (builtIn ?? ids[0]).uint64Value
    }

    /// Calls a `(UInt64) -> float` method by name, if the object has it with exactly that signature.
    private func float(_ name: String, _ target: NSObject, _ id: UInt64) -> Float? {
        let selector = NSSelectorFromString(name)
        guard Self.signature(target, selector, returns: ["f"], argument: "Q"), let imp = target.method(for: selector) else { return nil }
        return unsafeBitCast(imp, to: FloatForID.self)(target, selector, id)
    }

    /// Calls a `(UInt64) -> BOOL` method by name, if the object has it with exactly that signature.
    private func bool(_ name: String, _ target: NSObject, _ id: UInt64) -> Bool? {
        let selector = NSSelectorFromString(name)
        guard Self.signature(target, selector, returns: ["B", "c"], argument: "Q"), let imp = target.method(for: selector) else { return nil }
        return unsafeBitCast(imp, to: BoolForID.self)(target, selector, id).boolValue
    }

    /// Whether `target` implements `selector` returning one of `returns` (Objective-C type codes) and
    /// taking `argument` as its one argument (or none).
    private static func signature(_ target: NSObject, _ selector: Selector, returns: Set<String>, argument: String?) -> Bool {
        guard target.responds(to: selector), let m = class_getInstanceMethod(type(of: target), selector) else { return false }
        let ret = method_copyReturnType(m)
        defer { free(ret) }
        guard returns.contains(String(cString: ret)) else { return false }
        let count = method_getNumberOfArguments(m)   // self and _cmd, then the real ones
        guard let argument else { return count == 2 }
        guard count == 3, let arg = method_copyArgumentType(m, 2) else { return false }
        defer { free(arg) }
        return String(cString: arg) == argument
    }
}
