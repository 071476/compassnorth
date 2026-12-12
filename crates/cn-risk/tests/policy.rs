use cn_domain::{Route, Surface, UserProfile};
use cn_risk::{RiskInput, RiskLevel, assess_risk};

fn route(distance_km: f64, elevation_gain_m: f64, surface: Surface) -> Route {
    Route {
        id: "t".into(),
        name: "Test".into(),
        distance_km,
        elevation_gain_m,
        surface,
    }
}

/// A calm, easy outing: no rule should fire for the default profile.
fn base_input() -> RiskInput {
    RiskInput {
        route: route(15.0, 300.0, Surface::Dirt), // difficulty 15.84
        profile: UserProfile::default_hiker(),
        temperature_c: 20.0,
        wind_kmh: 10.0,
        precipitation_mm: 0.0,
        thunderstorm_probability: 0.0,
        hours_until_sunset: 8.0,
        water_liters: 3.0,
        outlook: Vec::new(),
        forecast_age_h: 0.0,
    }
}

#[test]
fn calm_day_for_default_profile_has_no_reasons() {
    let result = assess_risk(&base_input());

    assert_eq!(result.level, RiskLevel::Low);
    assert!(result.reasons.is_empty());
}

#[test]
fn inexperienced_hiker_gets_the_strict_difficulty_limit() {
    let mut strict = base_input();
    strict.profile.experience_level = 2;

    let strict_result = assess_risk(&strict);
    let relaxed_result = assess_risk(&base_input());

    assert!(strict_result.score >= 15.0);
    assert!(
        strict_result
            .reasons
            .iter()
            .any(|r| r.contains("inexperienced hiker"))
    );
    assert!(
        !relaxed_result
            .reasons
            .iter()
            .any(|r| r.contains("Route difficulty"))
    );
}

#[test]
fn unfit_hiker_gets_fitness_warning_on_demanding_route() {
    let mut input = base_input();
    input.profile.fitness_level = 2;

    let result = assess_risk(&input);

    assert!(result.score >= 15.0);
    assert!(result.reasons.iter().any(|r| r.contains("fitness")));
}

#[test]
fn stale_forecast_adds_a_warning() {
    let mut input = base_input();
    input.forecast_age_h = 6.0;

    let result = assess_risk(&input);

    assert!(result.score >= 10.0);
    assert!(result.reasons.iter().any(|r| r.contains("h old")));
}

#[test]
fn fresh_forecast_adds_no_warning() {
    let mut input = base_input();
    input.forecast_age_h = 0.5;

    let result = assess_risk(&input);

    assert!(result.reasons.is_empty());
}

#[test]
fn strict_difficulty_boundary_for_inexperienced_hiker() {
    // Flat paved routes: 25.0 km scores exactly 15.0, 25.1 km just above.
    let mut input = base_input();
    input.profile.experience_level = 2;

    input.route = route(25.0, 0.0, Surface::Paved);
    let at_limit = assess_risk(&input);
    assert!(
        !at_limit
            .reasons
            .iter()
            .any(|r| r.contains("Route difficulty"))
    );

    input.route = route(25.1, 0.0, Surface::Paved);
    let over_limit = assess_risk(&input);
    assert!(
        over_limit
            .reasons
            .iter()
            .any(|r| r.contains("Route difficulty"))
    );
}
