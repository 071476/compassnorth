use cn_domain::{Route, Surface, UserProfile};

const ASCENT_METERS_PER_HOUR: f64 = 600.0;
const MIN_PACE_KMH: f64 = 0.5;

fn surface_factor(surface: Surface) -> f64 {
    match surface {
        Surface::Paved => 1.0,
        Surface::Dirt => 1.05,
        Surface::Mixed => 1.15,
        Surface::Rocky => 1.25,
        Surface::Snow => 1.5,
    }
}

pub fn estimate_route_time(route: &Route, profile: &UserProfile) -> f64 {
    let pace = profile.average_pace_kmh.max(MIN_PACE_KMH);
    let walking_hours = route.distance_km / pace;
    let climbing_hours = route.elevation_gain_m / ASCENT_METERS_PER_HOUR;

    (walking_hours + climbing_hours) * surface_factor(route.surface)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn route(distance_km: f64, elevation_gain_m: f64, surface: Surface) -> Route {
        Route {
            id: "t".into(),
            name: "Test".into(),
            distance_km,
            elevation_gain_m,
            surface,
        }
    }

    #[test]
    fn flat_paved_route_uses_pace_only() {
        let hours = estimate_route_time(
            &route(9.0, 0.0, Surface::Paved),
            &UserProfile::default_hiker(),
        );
        assert!((hours - 2.0).abs() < 1e-9);
    }

    #[test]
    fn climbing_adds_one_hour_per_600_m() {
        let hours = estimate_route_time(
            &route(4.5, 600.0, Surface::Paved),
            &UserProfile::default_hiker(),
        );
        assert!((hours - 2.0).abs() < 1e-9);
    }

    #[test]
    fn snow_takes_longer_than_paved() {
        let profile = UserProfile::default_hiker();
        let paved = estimate_route_time(&route(10.0, 300.0, Surface::Paved), &profile);
        let snow = estimate_route_time(&route(10.0, 300.0, Surface::Snow), &profile);
        assert!(snow > paved);
    }
}
