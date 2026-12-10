const EARTH_RADIUS_KM: f64 = 6371.0;

/// Elevation changes smaller than this are treated as GPS noise.
pub const ELEVATION_NOISE_THRESHOLD_M: f64 = 3.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrackPoint {
    pub lat: f64,
    pub lon: f64,
    pub ele_m: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrackStats {
    pub distance_km: f64,
    pub ascent_m: f64,
    pub descent_m: f64,
}

pub fn haversine_km(a: &TrackPoint, b: &TrackPoint) -> f64 {
    let lat1 = a.lat.to_radians();
    let lat2 = b.lat.to_radians();
    let dlat = (b.lat - a.lat).to_radians();
    let dlon = (b.lon - a.lon).to_radians();

    let h = (dlat / 2.0).sin().powi(2) + lat1.cos() * lat2.cos() * (dlon / 2.0).sin().powi(2);

    2.0 * EARTH_RADIUS_KM * h.sqrt().asin()
}

pub fn analyze(points: &[TrackPoint]) -> TrackStats {
    let distance_km = points
        .windows(2)
        .map(|pair| haversine_km(&pair[0], &pair[1]))
        .sum();

    let mut ascent_m = 0.0;
    let mut descent_m = 0.0;
    let mut reference: Option<f64> = None;

    for ele in points.iter().filter_map(|p| p.ele_m) {
        match reference {
            None => reference = Some(ele),
            Some(r) => {
                let diff = ele - r;
                if diff.abs() >= ELEVATION_NOISE_THRESHOLD_M {
                    if diff > 0.0 {
                        ascent_m += diff;
                    } else {
                        descent_m += -diff;
                    }
                    reference = Some(ele);
                }
            }
        }
    }

    TrackStats {
        distance_km,
        ascent_m,
        descent_m,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pt(lat: f64, lon: f64, ele: Option<f64>) -> TrackPoint {
        TrackPoint {
            lat,
            lon,
            ele_m: ele,
        }
    }

    fn column(elevations: &[f64]) -> Vec<TrackPoint> {
        elevations
            .iter()
            .enumerate()
            .map(|(i, e)| pt(40.0 + i as f64 * 0.001, -105.0, Some(*e)))
            .collect()
    }

    #[test]
    fn empty_and_single_point_have_no_stats() {
        let empty = analyze(&[]);
        assert_eq!(empty.distance_km, 0.0);
        assert_eq!(empty.ascent_m, 0.0);

        let single = analyze(&[pt(40.0, -105.0, Some(1600.0))]);
        assert_eq!(single.distance_km, 0.0);
        assert_eq!(single.descent_m, 0.0);
    }

    #[test]
    fn one_degree_of_latitude_is_about_111_km() {
        let d = haversine_km(&pt(40.0, -105.0, None), &pt(41.0, -105.0, None));
        assert!((d - 111.19).abs() < 0.1, "got {d}");
    }

    #[test]
    fn steady_climb_accumulates_ascent() {
        let stats = analyze(&column(&[0.0, 10.0, 20.0]));
        assert!((stats.ascent_m - 20.0).abs() < 1e-6);
        assert_eq!(stats.descent_m, 0.0);
    }

    #[test]
    fn small_wiggles_are_ignored_as_noise() {
        let stats = analyze(&column(&[100.0, 101.0, 100.0, 102.0, 100.0]));
        assert_eq!(stats.ascent_m, 0.0);
        assert_eq!(stats.descent_m, 0.0);
    }

    #[test]
    fn climb_then_descent_are_tracked_separately() {
        let stats = analyze(&column(&[0.0, 50.0, 10.0]));
        assert!((stats.ascent_m - 50.0).abs() < 1e-6);
        assert!((stats.descent_m - 40.0).abs() < 1e-6);
    }

    #[test]
    fn missing_elevation_still_counts_distance() {
        let points = vec![pt(40.0, -105.0, None), pt(40.01, -105.0, None)];
        let stats = analyze(&points);
        assert!(stats.distance_km > 1.0);
        assert_eq!(stats.ascent_m, 0.0);
    }
}
