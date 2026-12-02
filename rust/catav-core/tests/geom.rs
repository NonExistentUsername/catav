use catav_core::geom::{Point, Rect, Size, Vector, clamp, lerp, smoothstep};

#[test]
fn point_arithmetic() {
    let (a, b) = (Point::new(1., 2.), Point::new(4., 6.));
    assert_eq!(a + b, Point::new(5., 8.));
    assert_eq!(b - a, Point::new(3., 4.));
    assert_eq!(a * 3., Point::new(3., 6.));
    assert_eq!(a + Vector::new(0.5, -1.), Point::new(1.5, 1.));
}

#[test]
fn point_length_normalized_distance() {
    assert_eq!(Point::new(3., 4.).length(), 5.);
    assert_eq!(Point::new(3., 4.).normalized(), Point::new(0.6, 0.8));
    assert_eq!(Point::ZERO.normalized(), Point::ZERO);
    assert_eq!(Point::new(1., 1.).distance(Point::new(4., 5.)), 5.);
}

#[test]
fn lerps_and_clamp() {
    assert_eq!(
        Point::lerp(Point::new(0., 10.), Point::new(10., 20.), 0.5),
        Point::new(5., 15.)
    );
    assert_eq!(
        Vector::lerp(Vector::new(0., 2.), Vector::new(4., 4.), 0.25),
        Vector::new(1., 2.5)
    );
    assert_eq!(
        Vector::new(1., 2.) + Vector::new(3., 4.),
        Vector::new(4., 6.)
    );
    assert_eq!(Vector::new(1., 2.) * 2., Vector::new(2., 4.));
    assert_eq!(lerp(2., 4., 0.5), 3.);
    assert_eq!(clamp(5., 0., 1.), 1.);
    assert_eq!(clamp(-5., 0., 1.), 0.);
    assert_eq!(smoothstep(0.5), 0.5);
    assert_eq!(smoothstep(2.), 1.);
}

#[test]
fn rect_edges() {
    let r = Rect::new(2., 4., 10., 6.);
    assert_eq!((r.min_x(), r.max_x(), r.mid_x()), (2., 12., 7.));
    assert_eq!((r.min_y(), r.max_y(), r.mid_y()), (4., 10., 7.));
    assert_eq!((r.width(), r.height()), (10., 6.));
}

#[test]
fn rect_edges_with_negative_size_are_standardized() {
    let r = Rect::new(12., 10., -10., -6.);
    assert_eq!((r.min_x(), r.max_x(), r.width()), (2., 12., 10.));
    assert_eq!((r.min_y(), r.max_y(), r.height()), (4., 10., 6.));
    assert_eq!(r.standardized(), Rect::new(2., 4., 10., 6.));
}

#[test]
fn inset_by() {
    assert_eq!(
        Rect::new(0., 0., 10., 4.).inset_by(2., 1.),
        Rect::new(2., 1., 6., 2.)
    );
    assert_eq!(
        Rect::new(0., 0., 10., 4.).inset_by(-1., -1.),
        Rect::new(-1., -1., 12., 6.)
    );
    assert_eq!(Rect::new(0., 0., 10., 4.).inset_by(6., 0.), Rect::ZERO);
}

#[test]
fn offset_by() {
    assert_eq!(
        Rect::new(1., 2., 3., 4.).offset_by(0.5, -2.),
        Rect::new(1.5, 0., 3., 4.)
    );
}

#[test]
fn contains_point_is_half_open() {
    let r = Rect::new(0., 0., 10., 4.);
    assert!(r.contains(Point::new(0., 0.)));
    assert!(r.contains(Point::new(9.9, 3.9)));
    assert!(!r.contains(Point::new(10., 2.)));
    assert!(!r.contains(Point::new(5., 4.)));
    assert!(!Rect::new(0., 0., 0., 4.).contains(Point::new(0., 1.)));
}

#[test]
fn contains_rect() {
    let r = Rect::new(0., 0., 10., 10.);
    assert!(r.contains_rect(&Rect::new(2., 2., 3., 3.)));
    assert!(r.contains_rect(&r));
    assert!(!r.contains_rect(&Rect::new(8., 8., 3., 3.)));
}

#[test]
fn union() {
    let a = Rect::new(0., 0., 4., 4.);
    let b = Rect::new(6., -2., 2., 3.);
    assert_eq!(a.union(&b), Rect::new(0., -2., 8., 6.));
}

#[test]
fn intersects() {
    let a = Rect::new(0., 0., 4., 4.);
    assert!(a.intersects(&Rect::new(3., 3., 4., 4.)));
    assert!(!a.intersects(&Rect::new(4., 0., 4., 4.)));
}

#[test]
fn defaults_and_size() {
    assert_eq!(Rect::default(), Rect::ZERO);
    assert_eq!(
        Size::new(2., 3.),
        Size {
            width: 2.,
            height: 3.
        }
    );
    assert_eq!(
        Rect::from_origin_size(Point::new(1., 2.), Size::new(3., 4.)),
        Rect::new(1., 2., 3., 4.)
    );
    assert!(Rect::new(0., 0., 0., 5.).is_empty());
}
