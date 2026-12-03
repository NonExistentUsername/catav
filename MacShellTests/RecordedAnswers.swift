import Foundation

/// CatKit's answers, recorded from the Swift engine 1.0.0 shipped, that the differential tests
/// (SettingsBridgeTests, StatsPlacementTests, KeyboardTablesTests, PreviewTests) hold MacShell to:
/// `Fixtures/<Suite>.<test>.json` for each test, beside the artifacts CatKit wrote that MacShell
/// reads (a preferences domain, stats files, portraits), which the tests feed it byte for byte.
/// Each test asserts it has every case the live comparison had. The fixtures were recorded
/// from CatKit 1.0.0 before its deletion (phase 3b); re-recording is no longer possible, so they
/// are the reference now.
enum RecordedAnswers {
    static let directory = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
        .appendingPathComponent("Fixtures", isDirectory: true)

    static func url(_ file: String) -> URL { directory.appendingPathComponent(file) }

    /// The file `file` in `Fixtures/`, as recorded.
    static func data(_ file: String) throws -> Data { try Data(contentsOf: url(file)) }

    /// `Fixtures/<name>.json`.
    static func load<T: Decodable>(_ name: String, as type: T.Type = T.self) throws -> T {
        let decoder = JSONDecoder()
        decoder.nonConformingFloatDecodingStrategy = .convertFromString(positiveInfinity: "inf", negativeInfinity: "-inf", nan: "nan")
        return try decoder.decode(T.self, from: data(name + ".json"))
    }
}

/// A fingerprint of a test's generated inputs, in order (64-bit FNV-1a over one line per case): the
/// recorder stores it with the answers, and the test checks it generated the same inputs, so a
/// changed grid can't be held to answers recorded for another.
struct InputDigest {
    private var hash: UInt64 = 0xCBF2_9CE4_8422_2325

    mutating func add(_ line: String) {
        for byte in line.utf8 + [0x0A] {
            hash ^= UInt64(byte)
            hash = hash &* 0x0000_0100_0000_01B3
        }
    }

    var hex: String { String(hash, radix: 16) }
}
