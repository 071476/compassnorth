//! Machine-readable report: the public contract of `--json`.
//!
//! These types are deliberately separate from the domain types so the
//! JSON format only changes when we decide it should. Bump
//! `SCHEMA_VERSION` on any breaking change.

use cn_planner::PlanStatus;
use cn_risk::RiskLevel;
use cn_safety::Priority;
use serde::Serialize;

pub const SCHEMA_VERSION: u32 = 2;

#[derive(Debug, Serialize)]
pub struct Report {
    pub schema_version: u32,
    pub route: RouteOut,
    pub weather_now: HourOut,
    pub outlook: Vec<HourOut>,
    pub forecast: ForecastAgeOut,
    pub time_window: TimeWindowOut,
    pub risk: RiskOut,
    pub gear: Vec<GearOut>,
}

#[derive(Debug, Serialize)]
pub struct RouteOut {
    pub distance_km: f64,
    pub elevation_gain_m: f64,
    pub surface: String,
    pub source: String,
}

#[derive(Debug, Serialize)]
pub struct HourOut {
    pub time: String,
    pub temperature_c: f64,
    pub wind_kmh: f64,
    pub precipitation_mm: f64,
    pub precipitation_probability_pct: f64,
}

#[derive(Debug, Serialize)]
pub struct TimeWindowOut {
    pub sunset: String,
    pub estimated_hours: f64,
    pub margin_hours: f64,
    pub status: &'static str,
}

#[derive(Debug, Serialize)]
pub struct RiskOut {
    pub level: &'static str,
    pub score: f64,
    pub hours_until_sunset: f64,
    pub reasons: Vec<String>,
    pub recommendation: String,
}

#[derive(Debug, Serialize)]
pub struct GearOut {
    pub name: String,
    pub reason: String,
    pub priority: &'static str,
}

pub fn status_name(status: PlanStatus) -> &'static str {
    match status {
        PlanStatus::Comfortable => "comfortable",
        PlanStatus::Tight => "tight",
        PlanStatus::NotEnough => "not_enough",
    }
}

pub fn level_name(level: RiskLevel) -> &'static str {
    match level {
        RiskLevel::Low => "low",
        RiskLevel::Medium => "medium",
        RiskLevel::High => "high",
        RiskLevel::Critical => "critical",
    }
}

pub fn priority_name(priority: &Priority) -> &'static str {
    match priority {
        Priority::Required => "required",
        Priority::Recommended => "recommended",
    }
}

#[derive(Debug, Serialize)]
pub struct ForecastAgeOut {
    /// Hours between the forecast timestamp and the moment of analysis.
    pub age_hours: f64,
    /// True when the forecast is older than the freshness policy.
    pub stale: bool,
}

impl ForecastAgeOut {
    pub fn new(age_hours: f64, stale: bool) -> Self {
        Self {
            age_hours: (age_hours * 100.0).round() / 100.0,
            stale,
        }
    }
}
