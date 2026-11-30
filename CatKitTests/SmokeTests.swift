import Testing
@testable import CatKit

@Test func versionIsSet() {
    #expect(!CatKitInfo.version.isEmpty)
}
