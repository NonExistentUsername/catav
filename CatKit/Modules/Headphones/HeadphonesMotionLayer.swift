import CoreGraphics
import Foundation

/// While the put-on gesture plays, the headphones wait for its "on" marker, then pop in; without the
/// gesture (typing, asleep, budget) `PropsLayer`'s own pop-in stands.
struct HeadphonesMotionLayer: AnimationLayer {
    private var waitingForMarker = false
    private var popInFrom: TimeInterval?

    mutating func clipEvent(_ event: ClipEvent, _ ctx: inout AnimationContext) {
        switch event {
        case .started(Gesture.putOnHeadphones.clip): waitingForMarker = true; popInFrom = nil
        case .marker(Gesture.putOnHeadphones.clip, "on"): waitingForMarker = false; popInFrom = ctx.now
        case .ended(Gesture.putOnHeadphones.clip, _) where waitingForMarker: waitingForMarker = false; popInFrom = ctx.now
        default: break
        }
    }

    mutating func apply(_ frame: inout AnimationFrame, _ ctx: inout AnimationContext) {
        guard let i = frame.pose.props.firstIndex(where: { $0.id == .headphones }) else { return }
        if waitingForMarker { frame.pose.props[i].shown = 0; return }
        guard let from = popInFrom else { return }
        let u = CGFloat((ctx.now - from) / PropsLayer.popIn)
        if u >= 1 { popInFrom = nil; return }
        frame.pose.props[i].shown = ctx.reduceMotion ? PropsLayer.easeOut(u) : PropsLayer.overshoot(u)
    }
}
