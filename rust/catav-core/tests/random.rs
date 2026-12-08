use catav_core::random::{Random, module_draw};

fn bits(v: &[f64]) -> Vec<u64> {
    v.iter().map(|x| x.to_bits()).collect()
}

#[test]
fn next_u64_sequence_is_pinned() {
    let mut g = Random::new(42);
    let got: Vec<u64> = (0..4).map(|_| g.next_u64()).collect();
    assert_eq!(
        got,
        [
            0xbdd732262feb6e95,
            0x28efe333b266f103,
            0x47526757130f9f52,
            0x581ce1ff0e4ae394
        ]
    );
}

#[test]
fn in_closed_sequence_is_pinned() {
    let mut c = Random::new(7);
    let cases: [(f64, f64, [u64; 3]); 5] = [
        (
            0.0,
            1.0,
            [0x3fd8f2f879164c84, 0x3f9130f35fd0f180, 0x3fecd30810175626],
        ),
        (
            8.0,
            25.0,
            [0x4031e8e9a276db20, 0x402f620de39a1800, 0x40287b0d4de70f52],
        ),
        (
            -0.4,
            0.4,
            [0xbf9a40bdfc272a30, 0xbfc19add791acbb4, 0xbfd2b9d981148985],
        ),
        (
            0.0,
            2.0 * std::f64::consts::PI,
            [0x4004c449d64a831f, 0x3fe4d26c288d1781, 0x40181fcff2965a13],
        ),
        (5.0, 5.0, [0x4014000000000000; 3]),
    ];
    for (lo, hi, want) in cases {
        let got: Vec<f64> = (0..3).map(|_| c.in_closed(lo..=hi)).collect();
        assert_eq!(bits(&got), want, "range {lo}...{hi}");
    }
}

#[test]
fn in_half_open_sequence_is_pinned() {
    let mut h = Random::new(9);
    let cases: [(f64, f64, [u64; 3]); 2] = [
        (
            0.0,
            1.0,
            [0x3fdea5fd7ce0c0c8, 0x3fdb14bd0f5fd4c4, 0x3fd857ca896b136c],
        ),
        (
            0.0,
            3.7,
            [0x3ff1aaf36481bf18, 0x4004ff9bf8984a42, 0x40053be5e3b6f0b2],
        ),
    ];
    for (lo, hi, want) in cases {
        let got: Vec<f64> = (0..3).map(|_| h.in_half_open(lo..hi)).collect();
        assert_eq!(bits(&got), want, "range {lo}..<{hi}");
    }
}

#[test]
fn bool_sequence_is_pinned() {
    let mut b = Random::new(11);
    let got: String = (0..16).map(|_| if b.bool() { '1' } else { '0' }).collect();
    assert_eq!(got, "1000111000110111");
}

#[test]
fn module_draw_sequence_is_pinned() {
    let cases: [(&str, [u64; 3]); 3] = [
        (
            "dozing",
            [0x3fea9a5257937c19, 0x3fe0665f34dca16a, 0x3fccd7d6604c19c0],
        ),
        (
            "routines",
            [0x3fe5dbeda453f238, 0x3fdaa0c35346201c, 0x3fdd7ce10880d918],
        ),
        (
            "popcorn",
            [0x3fec5aa2187e49d2, 0x3fe1883e8633b448, 0x3fe30b049c2f20c3],
        ),
    ];
    for (name, want) in cases {
        let got: Vec<f64> = (0..3)
            .map(|d| module_draw(42, name, d, 0.0..=1.0))
            .collect();
        assert_eq!(bits(&got), want, "module {name}");
    }
}
