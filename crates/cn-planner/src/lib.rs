use cn_domain::thresholds::DAYLIGHT_MARGIN_COMFORT_H;
use cn_domain::{Route, Surface, UserProfile};

/// Meters of climbing that add one hour to the estimate (walking model,
/// not a safety threshold).
const ASCENT_METERS_PER_HOUR: f64 = 600.0;
const MIN_PACE_KMH: f64 = 0.5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanStatus {
    Comfortable,
    Tight,
    NotEnough,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoutePlan {
    pub estimated_hours: f64,
    pub buffer_hours: f64,
    pub status: PlanStatus,
}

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
    let pace = profile.average_pace_kmh.max(MIN_PACE_KMH) * profile.speed_factor();
    let walking_hours = route.distance_km / pace;
    let climbing_hours = route.elevation_gain_m / (ASCENT_METERS_PER_HOUR * profile.speed_factor());

    (walking_hours + climbing_hours) * surface_factor(route.surface)
}

pub fn evaluate_time_window(
    route: &Route,
    profile: &UserProfile,
    hours_until_sunset: f64,
) -> RoutePlan {
    let estimated_hours = estimate_route_time(route, profile);
    let buffer_hours = hours_until_sunset - estimated_hours;

    let status = if buffer_hours >= DAYLIGHT_MARGIN_COMFORT_H {
        PlanStatus::Comfortable
    } else if buffer_hours >= 0.0 {
        PlanStatus::Tight
    } else {
        PlanStatus::NotEnough
    };

    RoutePlan {
        estimated_hours,
        buffer_hours,
        status,
    }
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

    fn two_hour_route() -> Route {
        route(9.0, 0.0, Surface::Paved)
    }

    #[test]
    fn flat_paved_route_uses_pace_only() {
        let hours = estimate_route_time(&two_hour_route(), &UserProfile::default_hiker());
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

    #[test]
    fn plenty_of_daylight_is_comfortable() {
        let plan = evaluate_time_window(&two_hour_route(), &UserProfile::default_hiker(), 6.0);
        assert_eq!(plan.status, PlanStatus::Comfortable);
        assert!((plan.buffer_hours - 4.0).abs() < 1e-9);
    }

    #[test]
    fn exactly_two_hour_buffer_is_comfortable() {
        let plan = evaluate_time_window(&two_hour_route(), &UserProfile::default_hiker(), 4.0);
        assert_eq!(plan.status, PlanStatus::Comfortable);
    }

    #[test]
    fn one_hour_buffer_is_tight() {
        let plan = evaluate_time_window(&two_hour_route(), &UserProfile::default_hiker(), 3.0);
        assert_eq!(plan.status, PlanStatus::Tight);
    }

    #[test]
    fn small_margin_is_tight() {
        let plan = evaluate_time_window(&two_hour_route(), &UserProfile::default_hiker(), 2.5);
        assert_eq!(plan.status, PlanStatus::Tight);
    }

    #[test]
    fn not_enough_daylight_is_flagged() {
        let plan = evaluate_time_window(&two_hour_route(), &UserProfile::default_hiker(), 1.5);
        assert_eq!(plan.status, PlanStatus::NotEnough);
        assert!(plan.buffer_hours < 0.0);
    }
}
