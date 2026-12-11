import CCatav
import Foundation
import Testing
@testable import MacShell

@Suite struct CallLogTests {
    private func temporaryFolder() -> URL {
        FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    }

    @Test func nothingIsRecordedUnlessTheVariableIsSet() {
        #expect(CallLog.logFile(in: [:], inTestRunner: true) == nil)
        #expect(CallLog.logFile(in: ["CATAV_CALL_LOG": ""], inTestRunner: true) == nil)
        #expect(CallLog.logFile(in: ["CATAV_CALL_LOG_TEST": "wpm"], inTestRunner: true) == nil)
        if ProcessInfo.processInfo.environment["CATAV_CALL_LOG"] == nil { #expect(CallLog.file == nil) }
        var built = false
        func args() -> [CallLog.Value] { built = true; return [] }
        CallLog.record("catav_catalog_json", args(), .nothing, to: nil)
        #expect(!built)
    }

    @Test func theVariableNamesTheFile() {
        #expect(CallLog.logFile(in: ["CATAV_CALL_LOG": "/tmp/x"], inTestRunner: true) == URL(fileURLWithPath: "/tmp/x/calls.json"))
        #expect(CallLog.logFile(in: ["CATAV_CALL_LOG": "/tmp/x", "CATAV_CALL_LOG_TEST": "wpm"], inTestRunner: true) == URL(fileURLWithPath: "/tmp/x/wpm.json"))
    }

    @Test func theAppNeverLogsEvenWithTheVariableSet() {
        #expect(CallLog.logFile(in: ["CATAV_CALL_LOG": "/tmp/x"], inTestRunner: false) == nil)
        #expect(CallLog.logFile(in: ["CATAV_CALL_LOG": "/tmp/x", "CATAV_CALL_LOG_TEST": "wpm"], inTestRunner: false) == nil)
    }

    @Test func theTestRunnerIsRecognized() {
        #expect(CallLog.inTestRunner)
    }

    @Test func aLineHoldsTheCallItsArgumentsAndItsResult() throws {
        let url = temporaryFolder().appendingPathComponent("t.json")
        defer { try? FileManager.default.removeItem(at: url.deletingLastPathComponent()) }
        CallLog.record("catav_is_bedtime", [.string("{}"), .int(359)], .bool(true), to: url)
        CallLog.record("k", [.book(0), .double(1.5), .bool(true), .double(.nan), .double(.infinity), .string(nil),
                             .key(CatavKeyEvent(kind: 0, flags_down: false, code: 0x31, is_repeat: false, modifiers: 1))],
                       .nothing, to: url)
        let text = try String(contentsOf: url, encoding: .utf8)
        #expect(text == """
        {"args":["{}",359],"call":"catav_is_bedtime","result":true}
        {"args":[0,1.5,true,"nan","inf",null,{"code":49,"flags_down":false,"is_repeat":false,"kind":0,"modifiers":1}],"call":"k","result":null}

        """)
    }

    @Test func aKeysCharactersAreWrittenAsTheirKindOnly() throws {
        #expect(CallLog.kind(of: "") == "none")
        #expect(CallLog.kind(of: "\r") == "control")
        #expect(CallLog.kind(of: "\u{1}") == "control")
        #expect(CallLog.kind(of: "\u{7f}") == "control")
        #expect(CallLog.kind(of: "\u{F702}") == "function")
        #expect(CallLog.kind(of: "\u{F728}") == "function")
        #expect(CallLog.kind(of: "a") == "text")
        #expect(CallLog.kind(of: "é") == "text")
        #expect(CallLog.kind(of: "🐈") == "text")
        let url = temporaryFolder().appendingPathComponent("t.json")
        defer { try? FileManager.default.removeItem(at: url.deletingLastPathComponent()) }
        CallLog.record("catav_stats_record_key", [.characters("hunter2")], .nothing, to: url)
        let text = try String(contentsOf: url, encoding: .utf8)
        #expect(text.contains("\"text\""))
        #expect(!text.contains("hunter2"))
    }

    @Test func booksAreNumberedInTheOrderTheyAreMade() {
        let p1 = OpaquePointer(UnsafeMutableRawPointer.allocate(byteCount: 1, alignment: 1))
        let p2 = OpaquePointer(UnsafeMutableRawPointer.allocate(byteCount: 1, alignment: 1))
        defer {
            UnsafeMutableRawPointer(p1).deallocate()
            UnsafeMutableRawPointer(p2).deallocate()
        }
        let n = CallLog.newBook(p1)!
        #expect(CallLog.newBook(p2) == n + 1)
        #expect(CallLog.book(p1) == n)
        #expect(CallLog.freeBook(p1) == n)
        #expect(CallLog.book(p1) == nil)
        #expect(CallLog.newBook(nil) == nil)
        _ = CallLog.freeBook(p2)
    }
}
