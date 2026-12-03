import Testing
import MacShell

@Suite struct HeadphonesDetectionTests {
    @Test func detectionTable() {
        typealias D = HeadphonesDetection
        #expect(D.isHeadphones(transport: .builtIn, dataSourceIsHeadphones: true, name: "MacBook Pro Speakers"))
        #expect(!D.isHeadphones(transport: .builtIn, dataSourceIsHeadphones: false, name: "MacBook Pro Speakers"))
        #expect(D.isHeadphones(transport: .bluetooth, dataSourceIsHeadphones: false, name: "Living Room Speaker"))   // known limitation
        #expect(D.isHeadphones(transport: .usb, dataSourceIsHeadphones: false, name: "Jabra Evolve2 Headset"))
        #expect(!D.isHeadphones(transport: .usb, dataSourceIsHeadphones: false, name: "Scarlett 2i2"))
        #expect(!D.isHeadphones(transport: .other, dataSourceIsHeadphones: false, name: "LG HDR 4K"))
        // Final review: Macs that show the jack as its own built-in device, without a data source.
        #expect(D.isHeadphones(transport: .builtIn, dataSourceIsHeadphones: false, name: "External Headphones"))
    }
}
