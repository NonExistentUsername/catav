import QuartzCore

public extension PropID {
    static let foodBowl = PropID("foodBowl")
    static let litterPuffs = PropID("litterPuffs")
}

/// The food bowl on the keyboard's top edge while the cat eats; its fill is the kibble left.
public struct FoodBowl: Prop {
    public init() {}
    public var id: PropID { .foodBowl }
    public func state(_ facts: BrainFacts, at t: TimeInterval) -> Double? {
        let r = facts[Routines.self]
        // Only while the meal is really playing: anything that ends the activity (Nap Now, typing) takes the bowl.
        guard r.playing == .eat, let until = r.playingUntil, t < until, facts.activity.activityUntil > t else { return nil }
        return min(1, max(0, (until - t) / Activity.eatMeal.duration))
    }
    @MainActor public func makeDrawing(_ scene: PropScene) -> any PropDrawing { FoodBowlDrawing(scene: scene) }
}

/// Puffs of litter rising from behind the keyboard while the cat is out of sight in its litter box;
/// its fill is the seconds since the trip began (the puffs follow the clip's scratching).
public struct LitterPuffs: Prop {
    public init() {}
    public var id: PropID { .litterPuffs }
    public func state(_ facts: BrainFacts, at t: TimeInterval) -> Double? {
        let r = facts[Routines.self]
        guard r.playing == .litter, let until = r.playingUntil, t < until, facts.activity.activityUntil > t else { return nil }
        return Activity.litterTrip.duration - (until - t)
    }
    @MainActor public func makeDrawing(_ scene: PropScene) -> any PropDrawing { LitterPuffsDrawing(scene: scene) }
}

/// A small ceramic bowl in front of the cat (over its chin as it eats): cream glaze with a blue
/// band, a top-left rim highlight, an inner shadow, a mound of kibble that shrinks as it's eaten,
/// and a kibble or two hopping out at each bite. Pops in from its base; leaves by fading down.
@MainActor
final class FoodBowlDrawing: PropDrawing {
    let parts: [PropPart]
    private let group: CALayer
    private let mound: CAShapeLayer
    private let moundShade: CAShapeLayer
    private let hops: CAShapeLayer
    private let base: CGPoint
    private let rim: CGRect
    private var shownFill: Double = -1

    init(scene: PropScene) {
        let c = scene.layout.canvas
        let cx = scene.keyboard.midX, bottom = scene.keyboard.minY + 0.8
        base = CGPoint(x: cx, y: bottom)
        rim = CGRect(x: cx - 12, y: bottom - 9.6, width: 24, height: 5.2)
        group = LayerKit.group(c)

        let shadow = LayerKit.shape(c, fill: RGBA(0x000000, 0.28).cgColor)
        shadow.path = LayerKit.ellipse(CGPoint(x: cx + 0.6, y: bottom + 0.4), 10.5, 1.6)
        let inside = LayerKit.shape(c, fill: RGBA(0xCDBFA6).cgColor)
        inside.path = CGPath(ellipseIn: rim, transform: nil)
        let insideShade = LayerKit.shape(c, fill: RGBA(0x6E5E48, 0.35).cgColor)
        insideShade.path = CGPath(ellipseIn: rim.insetBy(dx: 2, dy: 0.6).offsetBy(dx: 0, dy: -0.5), transform: nil)
        moundShade = LayerKit.shape(c, fill: RGBA(0x5A3518).cgColor)
        mound = LayerKit.shape(c, fill: RGBA(0x9A6234).cgColor)
        let bodyPath = Self.bodyPath(rim: rim, bottom: bottom)
        let body = LayerKit.shape(c, fill: RGBA(0xF2EADB).cgColor, stroke: RGBA(0x9C8E78, 0.6).cgColor, width: 0.3)
        body.path = bodyPath
        let band = LayerKit.shape(c, fill: RGBA(0x3E6FB5).cgColor)
        band.path = Self.bandPath(rim: rim, bottom: bottom)
        let bm = LayerKit.shape(c, fill: CGColor(gray: 0, alpha: 1)); bm.path = bodyPath; band.mask = bm
        // Light from the upper left: a soft highlight on the left of the body, shade on the right.
        let sheen = CAGradientLayer(); sheen.frame = CGRect(origin: .zero, size: c)
        sheen.startPoint = CGPoint(x: rim.minX / c.width, y: 0.5); sheen.endPoint = CGPoint(x: rim.maxX / c.width, y: 0.5)
        sheen.colors = [RGBA(0xFFFFFF, 0.35).cgColor, RGBA(0xFFFFFF, 0).cgColor, RGBA(0x000000, 0.22).cgColor]
        sheen.locations = [0, 0.4, 1]
        let sm = LayerKit.shape(c, fill: CGColor(gray: 0, alpha: 1)); sm.path = bodyPath; sheen.mask = sm
        let rimLine = LayerKit.shape(c, stroke: RGBA(0xFFFFFF, 0.85).cgColor, width: 0.55)
        let rl = CGMutablePath()
        rl.addArc(center: CGPoint(x: rim.midX, y: rim.midY), radius: 1, startAngle: .pi * 1.05, endAngle: .pi * 1.6, clockwise: false,
                  transform: CGAffineTransform(translationX: rim.midX, y: rim.midY).scaledBy(x: rim.width / 2, y: rim.height / 2)
                    .translatedBy(x: -rim.midX, y: -rim.midY))
        rimLine.path = rl; rimLine.fillColor = nil; rimLine.lineCap = .round
        hops = LayerKit.shape(c, fill: RGBA(0x9A6234).cgColor, stroke: RGBA(0x4A2C14, 0.6).cgColor, width: 0.2)
        for l in [shadow, inside, insideShade, moundShade, mound, body, band] { group.addSublayer(l) }
        group.addSublayer(sheen)
        group.addSublayer(rimLine)
        group.addSublayer(hops)
        parts = [PropPart(anchor: .foreground, layer: group)]
    }

    func apply(_ pose: PropPose) {
        if abs(pose.fill - shownFill) > 0.01 {
            shownFill = pose.fill
            let (top, shade) = Self.moundPaths(rim: rim, amount: CGFloat(pose.fill))
            mound.path = top
            moundShade.path = shade
        }
        // A kibble or two hops out on bites (the clip munches from 2.4 s, in three spells).
        let elapsed = (1 - pose.fill) * Activity.eatMeal.duration
        let munching = (2.6..<9.4).contains(elapsed) || (12.6..<19.2).contains(elapsed) || (22.4..<26.8).contains(elapsed)
        if munching {
            let p = CGMutablePath()
            let u = elapsed.truncatingRemainder(dividingBy: 0.76) / 0.5
            if u < 1 {
                let side: CGFloat = Int(elapsed / 0.76) % 2 == 0 ? 1 : -1
                let x = rim.midX + side * (3 + 4 * CGFloat(u)), y = rim.minY + 1 - 5 * CGFloat(4 * u * (1 - u))
                p.addEllipse(in: CGRect(x: x - 0.7, y: y - 0.55, width: 1.4, height: 1.1))
            }
            hops.path = p
        } else if hops.path != nil {
            hops.path = nil
        }
        group.transform = CATransform3DConcat(LayerKit.scale(pose.shown, pose.shown, about: base),
                                              LayerKit.translation(0, 3 * pose.leaving))
        group.opacity = Float(1 - pose.leaving)
    }

    /// A shallow bowl: the rim's front half curving down to a narrower foot.
    static func bodyPath(rim: CGRect, bottom: CGFloat) -> CGPath {
        let p = CGMutablePath()
        let cy = rim.midY, rx = rim.width / 2, ry = rim.height / 2
        p.move(to: CGPoint(x: rim.minX, y: cy))
        for k in 0...24 {   // the rim's near half, left to right
            let a = CGFloat.pi - CGFloat(k) / 24 * .pi
            p.addLine(to: CGPoint(x: rim.midX + cos(a) * rx, y: cy + sin(a) * ry))
        }
        p.addCurve(to: CGPoint(x: rim.midX + 7.5, y: bottom - 0.6), control1: CGPoint(x: rim.maxX - 0.4, y: cy + 4),
                   control2: CGPoint(x: rim.midX + 9.5, y: bottom - 1.2))
        p.addLine(to: CGPoint(x: rim.midX + 7, y: bottom))
        p.addLine(to: CGPoint(x: rim.midX - 7, y: bottom))
        p.addLine(to: CGPoint(x: rim.midX - 7.5, y: bottom - 0.6))
        p.addCurve(to: CGPoint(x: rim.minX, y: cy), control1: CGPoint(x: rim.midX - 9.5, y: bottom - 1.2),
                   control2: CGPoint(x: rim.minX + 0.4, y: cy + 4))
        p.closeSubpath()
        return p
    }

    /// A blue band around the middle of the bowl, curving with it.
    static func bandPath(rim: CGRect, bottom: CGFloat) -> CGPath {
        let p = CGMutablePath()
        let cy = rim.midY + 2.6, rx = rim.width / 2 + 0.2, ry = rim.height / 2
        p.move(to: CGPoint(x: rim.minX - 1, y: cy))
        for k in 0...24 {
            let a = CGFloat.pi - CGFloat(k) / 24 * .pi
            p.addLine(to: CGPoint(x: rim.midX + cos(a) * rx, y: cy + sin(a) * ry))
        }
        for k in 0...24 {
            let a = CGFloat(k) / 24 * .pi
            p.addLine(to: CGPoint(x: rim.midX + cos(a) * rx, y: cy + 1.5 + sin(a) * ry))
        }
        p.closeSubpath()
        return p
    }

    /// A mound of kibble heaped above the rim's back half, its height by `amount` (1 full, 0 empty).
    static func moundPaths(rim: CGRect, amount: CGFloat) -> (top: CGPath, shade: CGPath) {
        let top = CGMutablePath(), shade = CGMutablePath()
        guard amount > 0.02 else { return (top, shade) }
        var rng = SplitMix64(seed: 77)
        let h = 3.6 * amount, w = rim.width * (0.55 + 0.35 * amount)
        for _ in 0..<Int(10 + 16 * amount) {
            let u = CGFloat(Double.random(in: -1...1, using: &rng)), v = CGFloat(Double.random(in: 0...1, using: &rng))
            let x = rim.midX + u * w / 2, y = rim.midY - v * h * (1 - u * u) + 0.4
            let r = CGRect(x: x - 0.85, y: y - 0.6, width: 1.7, height: 1.2)
            shade.addEllipse(in: r.offsetBy(dx: 0.2, dy: 0.3))
            top.addEllipse(in: r)
        }
        return (top, shade)
    }
}

/// Puffs of sand-colored litter rising above the keyboard's top edge from behind it, three per
/// scratch (the clip scratches from 5 s to 9 s), with a few grains arcing up and back.
@MainActor
final class LitterPuffsDrawing: PropDrawing {
    static let scratches: [Double] = [5.0, 5.6, 6.3, 7.0, 7.8, 8.5]

    let parts: [PropPart]
    private let puffs: CAShapeLayer
    private let tops: CAShapeLayer
    private let grains: CAShapeLayer
    private let edge: CGFloat
    private let center: CGFloat

    init(scene: PropScene) {
        let c = scene.layout.canvas
        edge = scene.keyboard.minY
        center = scene.keyboard.midX
        let group = LayerKit.group(c)
        puffs = LayerKit.shape(c, fill: RGBA(0xD8C7A3, 0.8).cgColor)
        tops = LayerKit.shape(c, fill: RGBA(0xF1E7D0, 0.7).cgColor)
        grains = LayerKit.shape(c, fill: RGBA(0xBFA97E).cgColor)
        group.addSublayer(puffs); group.addSublayer(tops); group.addSublayer(grains)
        parts = [PropPart(anchor: .scene, layer: group)]
    }

    func apply(_ pose: PropPose) {
        let t = pose.fill
        let p = CGMutablePath(), tp = CGMutablePath(), g = CGMutablePath()
        for (i, s) in Self.scratches.enumerated() where t >= s && t < s + 0.9 {
            let u = CGFloat((t - s) / 0.9)
            var rng = SplitMix64(seed: UInt64(i) &+ 41)
            for _ in 0..<4 {   // puffs billow up, grow, and thin out at the end
                let x = center + CGFloat(Double.random(in: -18...18, using: &rng)) + CGFloat(u) * CGFloat(Double.random(in: -3...3, using: &rng))
                let rise = CGFloat(Double.random(in: 10...17, using: &rng))
                let y = edge + 4 - rise * (1 - (1 - u) * (1 - u))
                let fade = u < 0.65 ? 1 : max(0, 1 - (u - 0.65) / 0.35)
                let r = (2.4 + 3.6 * u) * fade
                guard r > 0.2 else { continue }
                p.addEllipse(in: CGRect(x: x - r, y: y - r * 0.8, width: 2 * r, height: 1.6 * r))
                tp.addEllipse(in: CGRect(x: x - r * 0.75, y: y - r * 0.85, width: 1.3 * r, height: 0.75 * r))
            }
            for _ in 0..<6 {   // a few grains arc up and fall back behind the keyboard
                let x0 = center + CGFloat(Double.random(in: -14...14, using: &rng))
                let vx = CGFloat(Double.random(in: -10...10, using: &rng)), vy = CGFloat(Double.random(in: 18...28, using: &rng))
                let tt = u * 0.9
                let x = x0 + vx * tt, y = edge + 2 - vy * tt + 34 * tt * tt
                g.addEllipse(in: CGRect(x: x - 0.5, y: y - 0.5, width: 1, height: 1))
            }
        }
        puffs.path = p
        tops.path = tp
        grains.path = g
        let o = Float(min(1, max(0, pose.shown)) * (1 - pose.leaving))
        puffs.superlayer?.opacity = o
    }
}
