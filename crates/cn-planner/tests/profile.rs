use cn_domain::{Route, Surface, UserProfile};
use cn_planner::estimate_route_time;

fn route() -> Route {
    Route {
        id: "t".into(),
        name: "Test".into(),
        distance_km: 10.0,
        elevation_gain_m: 600.0,
        surface: Surface::Dirt,
    }
}

fn profile_with(fitness: u8) -> UserProfile {
    let mut p = UserProfile::default_hiker();
    p.fitness_level = fitness;
    p
}

#[test]
fn unfit_hiker_takes_longer_than_default() {
    let slow = estimate_route_time(&route(), &profile_with(2));
    let normal = estimate_route_time(&route(), &UserProfile::default_hiker());
    assert!(slow > normal, "slow={slow} normal={normal}");
}

#[test]
fn fit_hiker_takes_less_time_than_default() {
    let fast = estimate_route_time(&route(), &profile_with(9));
    let normal = estimate_route_time(&route(), &UserProfile::default_hiker());
    assert!(fast < normal);
}

#[test]
fn default_hiker_keeps_the_original_estimate() {
    // 10 km at 4.5 km/h + 600 m of climbing + dirt factor, fitness 5 (neutral).
    let hours = estimate_route_time(&route(), &UserProfile::default_hiker());
    let expected = (10.0 / 4.5 + 1.0) * 1.05;
    assert!((hours - expected).abs() < 1e-9);
}
