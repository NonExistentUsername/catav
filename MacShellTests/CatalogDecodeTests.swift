import Testing
@testable import MacShell

@Suite struct CatalogDecodeTests {
    // The shipped catalog must decode: `BehaviorCatalog.standard` falls back to an empty catalog when it doesn't,
    // and an empty Settings or a zero sleep delay would go unnoticed.
    @Test func theCoreCatalogDecodes() throws {
        let catalog = try #require(CoreQuery.catalog())
        #expect(!catalog.settingsOrder.isEmpty)
        #expect(catalog.sleepDelay > 0)
    }
}
