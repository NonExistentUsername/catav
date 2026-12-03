import Foundation
import Testing

// The recorder of the differential tests' fixtures (`RecordedAnswers`): CatKit, 1.0.0's Swift
// engine, asked every question SettingsBridgeTests, StatsPlacementTests, KeyboardTablesTests and
// PreviewTests ask MacShell, over the same inputs (theirs, from their generators), its answers and
// the artifacts it wrote saved to `MacShellTests/Fixtures/`. It needs CatKit, so it ran once,
// before phase 3b deleted CatKit, and went with it: this directory is the only part of
// MacShellTests that imports CatKit.
//
//   CATAV_RECORD_SHELL_FIXTURES=1 make test FILTER=MacShellTests.ShellFixtureRecorder
//
// (Only this suite: the tests read the fixtures it writes.) Without the variable it is skipped.

@Suite(.enabled(if: FixtureRecorder.isOn, "records only with CATAV_RECORD_SHELL_FIXTURES=1"))
struct ShellFixtureRecorder {}

/// Writes the fixtures.
enum FixtureRecorder {
    static let isOn = ProcessInfo.processInfo.environment["CATAV_RECORD_SHELL_FIXTURES"] == "1"

    /// `value` as `Fixtures/<name>.json`, read back as `T` to check: sorted keys, numbers as
    /// `JSONEncoder` writes them (the shortest that reads back the same), one top-level member and
    /// one record of an array of records per line, a list of numbers 16 to a line.
    static func write<T: Codable>(_ value: T, _ name: String) throws {
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.sortedKeys, .withoutEscapingSlashes]
        encoder.nonConformingFloatEncodingStrategy = .convertToString(positiveInfinity: "inf", negativeInfinity: "-inf", nan: "nan")
        let data = lines(try encoder.encode(value))
        try write(data, to: name + ".json")
        let back = try RecordedAnswers.load(name, as: T.self)
        #expect(lines(try encoder.encode(back)) == data, "\(name) reads back as written")
    }

    static func write(_ data: Data, to file: String) throws {
        try FileManager.default.createDirectory(at: RecordedAnswers.directory, withIntermediateDirectories: true)
        try data.write(to: RecordedAnswers.url(file), options: .atomic)
    }

    /// Compact JSON laid out in lines (whitespace only).
    static func lines(_ json: Data) -> Data {
        let bytes = [UInt8](json)
        let (quote, backslash, comma, newline) = (UInt8(ascii: "\""), UInt8(ascii: "\\"), UInt8(ascii: ","), UInt8(ascii: "\n"))
        let opens: Set<UInt8> = [UInt8(ascii: "{"), UInt8(ascii: "[")], closes: Set<UInt8> = [UInt8(ascii: "}"), UInt8(ascii: "]")]
        // Each open container: how many elements to a line (0: all on one), and whether its
        // brackets stand on their own lines.
        var stack: [(perLine: Int, broken: Bool, commas: Int)] = []
        var out: [UInt8] = []
        var inString = false, escaped = false
        for (i, b) in bytes.enumerated() {
            if inString {
                out.append(b)
                if escaped { escaped = false } else if b == backslash { escaped = true } else if b == quote { inString = false }
                continue
            }
            if b == quote {
                inString = true
                out.append(b)
            } else if opens.contains(b) {
                out.append(b)
                let next = i + 1 < bytes.count ? bytes[i + 1] : 0
                let frame: (perLine: Int, broken: Bool, commas: Int) =
                    if closes.contains(next) { (0, false, 0) }                           // empty
                    else if b == UInt8(ascii: "{") { stack.isEmpty ? (1, true, 0) : (0, false, 0) }
                    else if opens.contains(next) { (1, true, 0) }                         // records
                    else { (16, false, 0) }                                               // numbers, strings
                stack.append(frame)
                if frame.broken { out.append(newline) }
            } else if closes.contains(b) {
                if stack.removeLast().broken { out.append(newline) }
                out.append(b)
            } else if b == comma {
                out.append(b)
                stack[stack.count - 1].commas += 1
                let f = stack[stack.count - 1]
                if f.perLine > 0, f.commas % f.perLine == 0 { out.append(newline) }
            } else {
                out.append(b)
            }
        }
        out.append(newline)
        return Data(out)
    }
}
