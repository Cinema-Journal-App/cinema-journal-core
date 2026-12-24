use yingjian_core::models::geo::*;

fn point(latitude: f64, longitude: f64) -> Coordinate {
    Coordinate {
        latitude,
        longitude,
    }
}

#[test]
fn beijing_reference_and_mainland_round_trips() {
    let p = point(39.908823, 116.39747);
    let gcj = wgs84_to_gcj02(p);
    assert!((gcj.latitude - 39.9102265).abs() < 0.000001);
    assert!((gcj.longitude - 116.4037136).abs() < 0.000001);
    for p in [
        p,
        point(31.2304, 121.4737),
        point(22.5431, 114.0579),
        point(22.271, 113.5767),
        point(19.995, 110.33),
        point(43.8256, 87.6168),
        point(29.65, 91.12),
        point(30.657, 104.066),
    ] {
        let gcj = wgs84_to_gcj02(p);
        assert_ne!(gcj, p);
        let restored = gcj02_to_wgs84(gcj);
        assert!(
            (restored.latitude - p.latitude).abs() < 1e-7
                && (restored.longitude - p.longitude).abs() < 1e-7,
            "{p:?}"
        );
    }
}
#[test]
fn hong_kong_macao_taiwan_and_overseas_are_unchanged() {
    for p in [
        point(22.3193, 114.1694),
        point(22.40, 113.97),
        point(22.1987, 113.5439),
        point(22.15, 113.56),
        point(25.04, 121.56),
        point(24.45, 118.34),
        point(35.69, 139.70),
        point(37.5665, 126.978),
        point(21.0278, 105.8342),
        point(13.7563, 100.5018),
        point(51.51, -0.12),
        point(1.35, 103.82),
    ] {
        assert_eq!(wgs84_to_gcj02(p), p);
        assert_eq!(gcj02_to_wgs84(p), p);
    }
}
