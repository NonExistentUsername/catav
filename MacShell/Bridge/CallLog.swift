#if DEBUG
import CCatav
import Foundation
import Synchronization

/// A Debug build's record of the C calls `CoreQuery` and `RustStats` make: one JSON line per call,
/// `{"args":[…],"call":"<C function>","result":…}`, appended to a file. Inert unless the process
/// is the test runner and the environment variable `CATAV_CALL_LOG` names a folder;
/// `CATAV_CALL_LOG_TEST` names the file in it (`calls` if unset). The app never logs, even a Debug
/// build with the variable set: the calls include the code and time of every key it is sent.
/// A key's characters are never written, only their kind.
enum CallLog {
    enum Value: Encodable {
        case string(String?), int(Int64), double(Double), bool(Bool)
        /// A stats book's ordinal.
        case book(Int?)
        case key(CatavKeyEvent)
        /// Written as `kind(of:)`, never the text.
        case characters(String)
        /// No result: null.
        case nothing

        private struct Key: Encodable {
            let event: CatavKeyEvent

            private enum CodingKeys: String, CodingKey { case code, flags_down, is_repeat, kind, modifiers }

            func encode(to encoder: any Encoder) throws {
                var c = encoder.container(keyedBy: CodingKeys.self)
                try c.encode(event.code, forKey: .code)
                try c.encode(event.flags_down, forKey: .flags_down)
                try c.encode(event.is_repeat, forKey: .is_repeat)
                try c.encode(event.kind, forKey: .kind)
                try c.encode(event.modifiers, forKey: .modifiers)
            }
        }

        func encode(to encoder: any Encoder) throws {
            var c = encoder.singleValueContainer()
            switch self {
            case .string(let s): try c.encode(s)
            case .int(let n): try c.encode(n)
            case .double(let d): try c.encode(d)
            case .bool(let b): try c.encode(b)
            case .book(let n): try c.encode(n)
            case .key(let e): try c.encode(Key(event: e))
            case .characters(let s): try c.encode(CallLog.kind(of: s))
            case .nothing: try c.encodeNil()
            }
        }
    }

    /// `<CATAV_CALL_LOG>/<CATAV_CALL_LOG_TEST, or "calls">.json`; nil unless `inTestRunner` and
    /// CATAV_CALL_LOG is set and not empty.
    static func logFile(in environment: [String: String], inTestRunner: Bool) -> URL? {
        guard inTestRunner, let folder = environment["CATAV_CALL_LOG"], !folder.isEmpty else { return nil }
        let name = environment["CATAV_CALL_LOG_TEST"].flatMap { $0.isEmpty ? nil : $0 } ?? "calls"
        return URL(fileURLWithPath: folder).appendingPathComponent("\(name).json")
    }

    /// Whether this process is `xctest`, the runner that hosts MacShellTests. The test is on the
    /// main executable's name: the app's executable is Catav, so no launch of the app, whatever its
    /// environment or arguments, can satisfy it (an environment variable or a linked XCTest
    /// framework could be present in an app; the executable can't be renamed by the person).
    static let inTestRunner = Bundle.main.executableURL?.lastPathComponent == "xctest"

    /// This process's file, read once.
    static let file: URL? = logFile(in: ProcessInfo.processInfo.environment, inTestRunner: inTestRunner)

    /// "none", "control", "function" or "text": all a key's characters ever show of themselves.
    static func kind(of characters: String) -> String {
        guard let first = characters.unicodeScalars.first else { return "none" }
        switch first.value {
        case 0..<0x20, 0x7F: return "control"
        case 0xF700...0xF8FF: return "function"
        default: return "text"
        }
    }

    private struct Line: Encodable {
        let args: [Value]
        let call: String
        let result: Value
    }

    private static let writing = Mutex(())

    /// Appends one line to `file` (creating its folder); with `file` nil it returns at once,
    /// evaluating neither autoclosure.
    static func record(_ call: String, _ args: @autoclosure () -> [Value], _ result: @autoclosure () -> Value,
                       to file: URL? = CallLog.file) {
        guard let file else { return }
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.sortedKeys, .withoutEscapingSlashes]
        encoder.nonConformingFloatEncodingStrategy = .convertToString(positiveInfinity: "inf", negativeInfinity: "-inf", nan: "nan")
        writing.withLock { _ in
            do {
                var line = try encoder.encode(Line(args: args(), call: call, result: result()))
                line.append(0x0A)
                try FileManager.default.createDirectory(at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
                if !FileManager.default.fileExists(atPath: file.path) {
                    guard FileManager.default.createFile(atPath: file.path, contents: nil) else {
                        throw CocoaError(.fileWriteUnknown)
                    }
                }
                let handle = try FileHandle(forWritingTo: file)
                defer { try? handle.close() }
                try handle.seekToEnd()
                try handle.write(contentsOf: line)
            } catch {
                fatalError("The call log \(file.path) can't be written: \(error)")
            }
        }
    }

    // MARK: - Books

    private struct Books {
        var next = 0
        var ordinals: [UInt: Int] = [:]
    }

    private static let books = Mutex(Books())

    /// Assigns the next ordinal (0, 1, …); nil for NULL.
    static func newBook(_ book: OpaquePointer?) -> Int? {
        guard let book else { return nil }
        return books.withLock { b in
            let ordinal = b.next
            b.next += 1
            b.ordinals[UInt(bitPattern: book)] = ordinal
            return ordinal
        }
    }

    /// A live book's ordinal.
    static func book(_ book: OpaquePointer) -> Int? {
        books.withLock { $0.ordinals[UInt(bitPattern: book)] }
    }

    /// A book's ordinal, forgotten.
    static func freeBook(_ book: OpaquePointer) -> Int? {
        books.withLock { $0.ordinals.removeValue(forKey: UInt(bitPattern: book)) }
    }

    /// An owned C string's text, not freed.
    static func text(_ s: UnsafeMutablePointer<CChar>?) -> String? {
        s.map { String(cString: $0) }
    }
}
#endif
