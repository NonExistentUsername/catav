import CoreGraphics
import Testing
@testable import CatKit

@Suite struct PlacementTests {
    let visible = CGRect(x: 0, y: 80, width: 1512, height: 870) // above a Dock
    let size = CGSize(width: 180, height: 155)

    @Test func anchorRoundTrip() {
        let frames = [
            CGRect(x: 30, y: 100, width: 180, height: 155),      // bottom left
            CGRect(x: 1300, y: 110, width: 180, height: 155),    // bottom right
            CGRect(x: 40, y: 760, width: 180, height: 155),      // top left
            CGRect(x: 1290, y: 740, width: 180, height: 155),    // top right
        ]
        let corners: [ScreenCorner] = [.bottomLeft, .bottomRight, .topLeft, .topRight]
        for (f, c) in zip(frames, corners) {
            let a = Placement.anchor(for: f, on: visible, displayID: 1)
            #expect(a.corner == c)
            let back = Placement.frame(for: a, size: f.size, visibleFrames: [1: visible], mainID: 1)
            #expect(abs(back.minX - f.minX) < 0.001 && abs(back.minY - f.minY) < 0.001)
        }
    }

    @Test func restoresOntoMainWhenDisplayMissing() {
        let a = CornerAnchor(displayID: 99, corner: .bottomRight, offset: CGVector(dx: 16, dy: 16))
        let f = Placement.frame(for: a, size: size, visibleFrames: [1: visible], mainID: 1)
        #expect(visible.contains(f))
        #expect(abs(f.maxX - (visible.maxX - 16)) < 0.001)
    }

    @Test func clampsWhenVisibleFrameShrinks() {
        let a = CornerAnchor(displayID: 1, corner: .bottomLeft, offset: CGVector(dx: 1400, dy: 900))
        let small = CGRect(x: 0, y: 0, width: 1024, height: 700)
        let f = Placement.frame(for: a, size: size, visibleFrames: [1: small], mainID: 1)
        #expect(small.contains(f))
    }

    @Test func clampMovesRectInside() {
        let r = Placement.clamp(CGRect(x: -50, y: 2000, width: 100, height: 100), into: visible)
        #expect(visible.contains(r))
    }

    @Test func defaultIsBottomRightAboveDock() {
        let f = Placement.defaultFrame(size: size, mainVisible: visible)
        #expect(abs(f.maxX - (visible.maxX - 16)) < 0.001)
        #expect(abs(f.minY - (visible.minY + 16)) < 0.001)
    }

    @Test func fullScreenDetectsExactMatch() {
        let screen = CGRect(x: 0, y: 0, width: 1512, height: 982)
        #expect(FullScreen.isFullScreen(appWindowBounds: [CGRect(x: 0, y: 0, width: 1512, height: 982)], screenFrame: screen))
    }

    @Test func fullScreenIgnoresSmallerWindow() {
        let screen = CGRect(x: 0, y: 0, width: 1512, height: 982)
        #expect(!FullScreen.isFullScreen(appWindowBounds: [CGRect(x: 0, y: 25, width: 1512, height: 957)], screenFrame: screen))
        #expect(!FullScreen.isFullScreen(appWindowBounds: [], screenFrame: screen))
    }
}
