use cn_domain::thresholds::*;
use cn_domain::{Route, UserProfile};
use cn_planner::{PlanStatus, evaluate_time_window};
use serde::{Deserialize, Serialize};

/// Rain above this amount (mm) in the current conditions is significant.
pub const SIGNIFICANT_RAIN_MM: f64 = 5.0;
/// Wind chill pairing: cool and breezy, in km/h.
pub const WIND_CHILL_SPEED_KMH: f64 = WIND_CHILL_KMH;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HourlyConditions {
    /// Short local time label, e.g. "15:00".
    pub hour_label: String,
    pub temperature_c: f64,
    pub wind_kmh: f64,
    pub precipitation_mm: f64,
    pub precipitation_probability: f64,
}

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
    /// Hourly conditions expected while the user is on the route.
    #[serde(default)]
    pub outlook: Vec<HourlyConditions>,
    /// Age of the forecast in use, in hours; 0.0 means fresh.
    #[serde(default)]
    pub forecast_age_h: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RiskAssessment {
    pub level: RiskLevel,
    pub score: f64,
    pub time_before_sunset: String,
    pub reasons: Vec<String>,
    pub recommendation: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum RiskLevel {
    Low,
    Medium,
    High,
    Critical,
}

pub fn assess_risk(input: &RiskInput) -> RiskAssessment {
    let mut score = 0.0;
    let mut reasons = Vec::new();

    // Temperature: heat and cold both hurt.
    if input.temperature_c > 30.0 {
        score += 25.0;
        reasons.push("High temperature increases dehydration risk".into());
    }
    if input.temperature_c <= EXTREME_COLD_C {
        score += 35.0;
        reasons.push("Extreme cold: exposed skin can freeze within minutes".into());
    } else if input.temperature_c <= FREEZING_C {
        score += 25.0;
        reasons.push("Freezing temperatures: hypothermia risk without proper layers".into());
    }

    // Wind and wind chill.
    if input.wind_kmh > STRONG_WIND_KMH {
        score += 15.0;
        reasons.push("Strong wind may make exposed sections unsafe".into());
    }
    if input.temperature_c <= WIND_CHILL_TEMP_C && input.wind_kmh >= WIND_CHILL_SPEED_KMH {
        score += 15.0;
        reasons.push("Wind chill: it will feel much colder than the measured temperature".into());
    }

    if input.precipitation_mm > SIGNIFICANT_RAIN_MM {
        score += 20.0;
        reasons.push("Significant precipitation expected".into());
    }

    // Above freezing, heavy rain chance means thunder; below freezing, it is snow.
    if input.thunderstorm_probability > 0.4 {
        if input.temperature_c > FREEZING_C {
            score += 35.0;
            reasons.push("Thunderstorm probability is elevated".into());
        } else {
            score += 20.0;
            reasons.push("Snow expected: reduced traction and visibility".into());
        }
    }

    // Storm timing: bad weather while on the route is worse than at home.
    // A severe storm (heavy precipitation AND strong wind) is never rated
    // below High, whatever the accumulated score says.
    let is_severe_storm = |h: &HourlyConditions| {
        h.precipitation_probability >= SEVERE_STORM_PROBABILITY_PCT
            && h.precipitation_mm >= SEVERE_STORM_PRECIPITATION_MM
            && h.wind_kmh >= SEVERE_STORM_WIND_KMH
    };
    let is_stormy = |h: &HourlyConditions| {
        h.precipitation_probability > STORM_PROBABILITY_PCT
            && h.precipitation_mm > STORM_PRECIPITATION_MM
    };

    let mut severe_storm = false;
    if let Some(hour) = input.outlook.iter().find(|h| is_severe_storm(h)) {
        severe_storm = true;
        score += 25.0;
        if hour.temperature_c > FREEZING_C {
            reasons.push(format!(
                "Severe storm expected around {}: heavy rain and strong wind while you are on the route",
                hour.hour_label
            ));
        } else {
            reasons.push(format!(
                "Severe snowstorm expected around {}: heavy snow and strong wind while you are on the route",
                hour.hour_label
            ));
        }
    } else if let Some(hour) = input.outlook.iter().find(|h| is_stormy(h)) {
        if hour.temperature_c > FREEZING_C {
            score += 25.0;
            reasons.push(format!(
                "Storm expected around {} while you are on the route",
                hour.hour_label
            ));
        } else {
            score += 20.0;
            reasons.push(format!(
                "Snow expected around {} while you are on the route",
                hour.hour_label
            ));
        }
    }

    // The temperature may drop below freezing during the outing.
    if input.temperature_c > FREEZING_C
        && let Some(coldest) = input.outlook.iter().min_by(|a, b| {
            a.temperature_c
                .partial_cmp(&b.temperature_c)
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        && coldest.temperature_c <= FREEZING_C
    {
        score += 15.0;
        reasons.push(format!(
            "Temperatures drop below freezing around {}",
            coldest.hour_label
        ));
    }

    let difficulty_limit = if input.profile.experience_level <= LOW_EXPERIENCE_LEVEL {
        ROUTE_DIFFICULTY_HARD_STRICT
    } else {
        ROUTE_DIFFICULTY_HARD
    };
    if input.route.difficulty_score() > difficulty_limit {
        score += 15.0;
        if input.route.difficulty_score() > ROUTE_DIFFICULTY_HARD {
            reasons.push("Route difficulty is high for the selected profile".into());
        } else {
            reasons.push("Route difficulty is high for an inexperienced hiker".into());
        }
    }

    if input.profile.fitness_level <= LOW_FITNESS_LEVEL
        && input.route.difficulty_score() > ROUTE_DIFFICULTY_HARD_STRICT
    {
        score += 15.0;
        reasons.push("Physical demand is high for the selected fitness level".into());
    }

    if input.forecast_age_h > FORECAST_MAX_AGE_HOURS {
        score += 10.0;
        reasons.push(format!(
            "Forecast is {:.1} h old: conditions may have changed, refresh when you have signal",
            input.forecast_age_h
        ));
    }

    let plan = evaluate_time_window(&input.route, &input.profile, input.hours_until_sunset);

    // Water: need grows with time on the trail and with heat.
    let required_water = plan.estimated_hours * WATER_LITERS_PER_HOUR
        + if input.temperature_c > HOT_C {
            EXTRA_WATER_LITERS_WHEN_HOT
        } else {
            0.0
        };
    if input.water_liters < required_water {
        score += 20.0;
        reasons.push(format!(
            "Water supply ({:.2} L) is below the estimated need ({:.2} L)",
            input.water_liters, required_water
        ));
    }

    match plan.status {
        PlanStatus::NotEnough => {
            score += 40.0;
            reasons.push("Estimated route time exceeds remaining daylight".into());
        }
        PlanStatus::Tight => {
            score += 20.0;
            reasons.push("Daylight margin after the route is under 2 hours".into());
        }
        PlanStatus::Comfortable => {}
    }

    // Severe storm floor: some combinations are never "just proceed".
    let mut level = level_for_score(score);
    if severe_storm && level < RiskLevel::High {
        level = RiskLevel::High;
    }

    let recommendation = match level {
        RiskLevel::Low => "Proceed with the planned route".into(),
        RiskLevel::Medium => {
            "Proceed with caution; monitor conditions and maintain a time buffer".into()
        }
        RiskLevel::High => {
            "Consider starting earlier, choosing a shorter route, or turning back early".into()
        }
        RiskLevel::Critical => "Do not proceed; choose an alternative day or route".into(),
    };

    RiskAssessment {
        level,
        score,
        time_before_sunset: format_time_before_sunset(input.hours_until_sunset),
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

fn format_time_before_sunset(hours: f64) -> String {
    let total_minutes = (hours.max(0.0) * 60.0).round() as i64;
    let h = total_minutes / 60;
    let m = total_minutes % 60;
    format!("{h} h {m:02} min until sunset")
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
            outlook: Vec::new(),
            forecast_age_h: 0.0,
        }
    }

    fn hour(label: &str, temp: f64, wind: f64, precip_mm: f64, prob: f64) -> HourlyConditions {
        HourlyConditions {
            hour_label: label.into(),
            temperature_c: temp,
            wind_kmh: wind,
            precipitation_mm: precip_mm,
            precipitation_probability: prob,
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
        assert!(
            result
                .reasons
                .iter()
                .any(|reason| reason.contains("Thunderstorm"))
        );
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
        assert!(
            result
                .reasons
                .iter()
                .any(|reason| reason.contains("exceeds remaining daylight"))
        );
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

    #[test]
    fn freezing_temperature_should_increase_risk() {
        let mut input = base_input();
        input.temperature_c = -5.0;

        let result = assess_risk(&input);

        assert!(result.score >= 25.0);
        assert!(result.reasons.iter().any(|r| r.contains("hypothermia")));
    }

    #[test]
    fn extreme_cold_scores_higher_than_freezing() {
        let mut freezing = base_input();
        freezing.temperature_c = -5.0;
        let mut extreme = base_input();
        extreme.temperature_c = -15.0;

        let cold = assess_risk(&freezing);
        let severe = assess_risk(&extreme);

        assert!(severe.score > cold.score);
        assert!(severe.reasons.iter().any(|r| r.contains("Extreme cold")));
    }

    #[test]
    fn wind_chill_should_increase_risk() {
        let mut input = base_input();
        input.temperature_c = 5.0;
        input.wind_kmh = 30.0;

        let result = assess_risk(&input);

        assert!(result.score >= 15.0);
        assert!(result.reasons.iter().any(|r| r.contains("Wind chill")));
    }

    #[test]
    fn long_route_needs_more_water() {
        let mut input = base_input();
        input.route.distance_km = 25.0;
        input.water_liters = 1.0;

        let result = assess_risk(&input);

        assert!(result.score >= 20.0);
        assert!(result.reasons.iter().any(|r| r.contains("Water supply")));
    }

    #[test]
    fn hot_day_needs_more_water() {
        let mut input = base_input();
        input.temperature_c = 32.0;
        input.water_liters = 1.5;

        let result = assess_risk(&input);

        assert!(result.reasons.iter().any(|r| r.contains("Water supply")));
    }

    #[test]
    fn time_before_sunset_is_a_duration_not_a_clock_time() {
        assert_eq!(format_time_before_sunset(4.1), "4 h 06 min until sunset");
    }

    #[test]
    fn storm_during_outing_should_name_the_hour() {
        let mut input = base_input();
        input.outlook = vec![hour("15:00", 12.0, 20.0, 3.0, 80.0)];

        let result = assess_risk(&input);

        assert!(result.score >= 25.0);
        assert!(
            result
                .reasons
                .iter()
                .any(|r| r.contains("Storm expected around 15:00"))
        );
        // Mild wind: a normal storm, rated by score alone (25 -> Medium).
        assert_eq!(result.level, RiskLevel::Medium);
    }

    #[test]
    fn severe_storm_is_never_below_high() {
        let mut input = base_input();
        input.outlook = vec![hour("15:00", 12.0, 35.0, 3.0, 85.0)];

        let result = assess_risk(&input);

        assert!(
            result
                .reasons
                .iter()
                .any(|r| r.contains("Severe storm expected around 15:00"))
        );
        // Score alone is Medium (25); the severity floor lifts it to High.
        assert_eq!(result.level, RiskLevel::High);
    }

    #[test]
    fn severe_snowstorm_is_never_below_high() {
        let mut input = base_input();
        input.temperature_c = 8.0;
        input.outlook = vec![hour("15:00", -3.0, 35.0, 3.0, 85.0)];

        let result = assess_risk(&input);

        assert!(
            result
                .reasons
                .iter()
                .any(|r| r.contains("Severe snowstorm expected around 15:00"))
        );
        assert!(
            result.score < 50.0,
            "score must map below High so the floor lifts it"
        );
        assert_eq!(result.level, RiskLevel::High);
    }

    #[test]
    fn storm_probability_without_rain_is_not_flagged() {
        let mut input = base_input();
        input.outlook = vec![hour("15:00", 12.0, 20.0, 0.1, 80.0)];

        let result = assess_risk(&input);

        assert!(!result.reasons.iter().any(|r| r.contains("Storm expected")));
    }

    #[test]
    fn temperature_drop_during_outing_should_warn() {
        let mut input = base_input();
        input.temperature_c = 8.0;
        input.outlook = vec![hour("18:00", -3.0, 10.0, 0.0, 10.0)];

        let result = assess_risk(&input);

        assert!(result.score >= 15.0);
        assert!(
            result
                .reasons
                .iter()
                .any(|r| r.contains("below freezing around 18:00"))
        );
    }

    #[test]
    fn benign_outlook_adds_no_risk() {
        let mut input = base_input();
        input.outlook = vec![hour("12:00", 18.0, 10.0, 0.0, 5.0)];

        let result = assess_risk(&input);

        assert_eq!(result.level, RiskLevel::Low);
        assert!(result.score < 25.0);
        assert!(result.reasons.is_empty());
    }

    #[test]
    fn freezing_rain_is_flagged_as_snow_not_thunderstorm() {
        let mut input = base_input();
        input.temperature_c = -5.0;
        input.thunderstorm_probability = 0.8;

        let result = assess_risk(&input);

        assert!(result.reasons.iter().any(|r| r.contains("Snow expected")));
        assert!(!result.reasons.iter().any(|r| r.contains("Thunderstorm")));
    }

    #[test]
    fn snow_hour_in_outlook_is_flagged_as_snow() {
        let mut input = base_input();
        input.outlook = vec![hour("15:00", -3.0, 20.0, 3.0, 80.0)];

        let result = assess_risk(&input);

        assert!(
            result
                .reasons
                .iter()
                .any(|r| r.contains("Snow expected around 15:00"))
        );
        assert!(!result.reasons.iter().any(|r| r.contains("Storm expected")));
    }

    #[test]
    fn tight_daylight_margin_adds_risk() {
        let mut input = base_input();
        input.route.distance_km = 6.0;
        input.route.elevation_gain_m = 0.0;
        input.hours_until_sunset = 2.5;

        let result = assess_risk(&input);

        assert!(
            result
                .reasons
                .iter()
                .any(|r| r.contains("Daylight margin after the route is under 2 hours"))
        );
    }
}
