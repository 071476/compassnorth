use cn_domain::{Route, UserProfile};
use cn_planner::{evaluate_time_window, PlanStatus};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RiskInput {
    pub route: Route,
    pub profile: UserProfile,
    pub temperature_c: f64,
    pub wind_kmh: f64,
    pub precipitation_mm: f64,
    pub thunderstorm_probability: f64,
    pub hours_until_sunset: f64,
    pub water_liters: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RiskAssessment {
    pub level: RiskLevel,
    pub score: f64,
    pub safe_until: String,
    pub reasons: Vec<String>,
    pub recommendation: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RiskLevel {
    Low,
    Medium,
    High,
    Critical,
}

pub fn assess_risk(input: &RiskInput) -> RiskAssessment {
    let mut score = 0.0;
    let mut reasons = Vec::new();

    if input.temperature_c > 30.0 {
        score += 25.0;
        reasons.push("High temperature increases dehydration risk".into());
    }

    if input.precipitation_mm > 5.0 {
        score += 20.0;
        reasons.push("Significant precipitation expected".into());
    }

    if input.thunderstorm_probability > 0.4 {
        score += 35.0;
        reasons.push("Thunderstorm probability is elevated".into());
    }

    if input.wind_kmh > 35.0 {
        score += 15.0;
        reasons.push("Strong wind may make exposed sections unsafe".into());
    }

    if input.route.difficulty_score() > 25.0 {
        score += 15.0;
        reasons.push("Route difficulty is high for the selected profile".into());
    }

    if input.water_liters < 1.5 {
        score += 20.0;
        reasons.push("Water supply may be insufficient".into());
    }

    let plan = evaluate_time_window(&input.route, &input.profile, input.hours_until_sunset);
    match plan.status {
        PlanStatus::NotEnough => {
            score += 40.0;
            reasons.push("Estimated route time exceeds remaining daylight".into());
        }
        PlanStatus::Tight => {
            score += 20.0;
            reasons.push("Daylight buffer is under 1 hour".into());
        }
        PlanStatus::Comfortable => {}
    }

    let level = level_for_score(score);

    let recommendation = match level {
        RiskLevel::Low => "Proceed with the planned route".into(),
        RiskLevel::Medium => "Proceed with caution; monitor conditions and maintain a time buffer".into(),
        RiskLevel::High => "Consider starting earlier, choosing a shorter route, or turning back early".into(),
        RiskLevel::Critical => "Do not proceed; choose an alternative day or route".into(),
    };

    RiskAssessment {
        level,
        score,
        safe_until: format_hours(input.hours_until_sunset),
        reasons,
        recommendation,
    }
}

fn level_for_score(score: f64) -> RiskLevel {
    match score {
        s if s < 25.0 => RiskLevel::Low,
        s if s < 50.0 => RiskLevel::Medium,
        s if s < 75.0 => RiskLevel::High,
        _ => RiskLevel::Critical,
    }
}

fn format_hours(hours: f64) -> String {
    let total_minutes = (hours * 60.0) as i64;
    let h = total_minutes / 60;
    let m = total_minutes % 60;
    format!("{h:02}:{m:02}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use cn_domain::{Route, Surface, UserProfile};

    fn base_route() -> Route {
        Route {
            id: "test-route".into(),
            name: "Test Trail".into(),
            distance_km: 10.0,
            elevation_gain_m: 200.0,
            surface: Surface::Dirt,
        }
    }

    fn base_input() -> RiskInput {
        RiskInput {
            route: base_route(),
            profile: UserProfile::default_hiker(),
            temperature_c: 20.0,
            wind_kmh: 10.0,
            precipitation_mm: 0.0,
            thunderstorm_probability: 0.0,
            hours_until_sunset: 6.0,
            water_liters: 2.0,
        }
    }

    #[test]
    fn low_risk_conditions_should_return_low() {
        let input = base_input();
        let result = assess_risk(&input);

        assert_eq!(result.level, RiskLevel::Low);
        assert!(result.score < 25.0);
    }

    #[test]
    fn thunderstorm_should_increase_risk() {
        let mut input = base_input();
        input.thunderstorm_probability = 0.8;

        let result = assess_risk(&input);

        assert!(result.score >= 35.0);
        assert!(result
            .reasons
            .iter()
            .any(|reason| reason.contains("Thunderstorm")));
    }

    #[test]
    fn critical_conditions_should_return_critical() {
        let mut input = base_input();
        input.temperature_c = 35.0;
        input.precipitation_mm = 10.0;
        input.thunderstorm_probability = 0.9;
        input.wind_kmh = 50.0;
        input.hours_until_sunset = 1.0;
        input.water_liters = 0.5;

        let result = assess_risk(&input);

        assert_eq!(result.level, RiskLevel::Critical);
    }

    #[test]
    fn route_longer_than_daylight_should_add_risk() {
        let mut input = base_input();
        input.hours_until_sunset = 1.0;

        let result = assess_risk(&input);

        assert!(result.score >= 40.0);
        assert!(result
            .reasons
            .iter()
            .any(|reason| reason.contains("exceeds remaining daylight")));
    }

    #[test]
    fn long_hard_route_with_little_daylight_should_be_critical() {
        let mut input = base_input();
        input.route.distance_km = 25.0;
        input.route.elevation_gain_m = 900.0;
        input.hours_until_sunset = 2.0;
        input.water_liters = 0.5;

        let result = assess_risk(&input);

        assert_eq!(result.level, RiskLevel::Critical);
    }

    #[test]
    fn score_boundaries_map_to_expected_levels() {
        assert_eq!(level_for_score(0.0), RiskLevel::Low);
        assert_eq!(level_for_score(24.9), RiskLevel::Low);
        assert_eq!(level_for_score(25.0), RiskLevel::Medium);
        assert_eq!(level_for_score(49.9), RiskLevel::Medium);
        assert_eq!(level_for_score(50.0), RiskLevel::High);
        assert_eq!(level_for_score(74.9), RiskLevel::High);
        assert_eq!(level_for_score(75.0), RiskLevel::Critical);
        assert_eq!(level_for_score(100.0), RiskLevel::Critical);
    }
}
