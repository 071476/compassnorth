//! Shared safety policy: the single source of truth for thresholds.
//!
//! Every crate that must decide "is it cold?", "is the daylight margin
//! tight?", or "is this a long day?" reads its values from here, so the
//! policy can be tuned in one place and never drifts apart between crates.

// ---- Temperature ----

/// At or below this temperature, hypothermia risk starts and insulated
/// gear is required.
pub const FREEZING_C: f64 = 0.0;
/// At or below this temperature, cold becomes extreme: exposed skin can
/// freeze within minutes.
pub const EXTREME_COLD_C: f64 = -10.0;
/// Above this temperature, the body needs extra water and sun protection.
pub const HOT_C: f64 = 25.0;
/// Below this temperature a warm mid-layer is recommended.
pub const WARM_LAYER_C: f64 = 5.0;

// ---- Wind ----

/// Wind chill matters when it is no warmer than this at the same time.
pub const WIND_CHILL_TEMP_C: f64 = 10.0;
/// Wind chill matters when the wind is at least this strong, in km/h.
pub const WIND_CHILL_KMH: f64 = 25.0;
/// Above this, wind alone may make exposed sections unsafe, in km/h.
pub const STRONG_WIND_KMH: f64 = 35.0;

// ---- Precipitation and storms ----

/// A forecast hour counts as stormy above this precipitation probability
/// (percent).
pub const STORM_PROBABILITY_PCT: f64 = 40.0;
/// A forecast hour counts as stormy above this precipitation amount (mm).
pub const STORM_PRECIPITATION_MM: f64 = 0.5;
/// Rain above this amount (mm) calls for waterproof gear.
pub const RAIN_GEAR_MM: f64 = 0.5;

// ---- Severe storm policy ----

/// A forecast hour is a SEVERE storm at or above this probability
/// (percent), and at or above the precipitation and wind values below.
/// A severe storm during the outing is never rated below High.
pub const SEVERE_STORM_PROBABILITY_PCT: f64 = 70.0;
/// A forecast hour is a severe storm at or above this precipitation (mm).
pub const SEVERE_STORM_PRECIPITATION_MM: f64 = 2.0;
/// A forecast hour is a severe storm at or above this wind speed (km/h).
pub const SEVERE_STORM_WIND_KMH: f64 = 30.0;

// ---- Water, food, and equipment ----

/// Water the body needs per hour on the trail, in liters.
pub const WATER_LITERS_PER_HOUR: f64 = 0.5;
/// Extra water needed on hot days, in liters.
pub const EXTRA_WATER_LITERS_WHEN_HOT: f64 = 0.5;
/// Outings longer than this need extra food and a way to treat water.
pub const LONG_ROUTE_H: f64 = 4.0;
/// Total climb above this calls for trekking poles, in meters.
pub const BIG_CLIMB_M: f64 = 800.0;

// ---- Daylight policy ----

/// Daylight margin after the route that counts as comfortable, in hours.
/// Below it the margin is tight: carry a headlamp and expect a risk
/// score penalty. Comfortable in the planner, headlamp in cn-safety,
/// and risk penalties in cn-risk must all agree on this single value.
pub const DAYLIGHT_MARGIN_COMFORT_H: f64 = 2.0;

// ---- Profile sensitivity ----

/// Routes scoring above this count as hard for an experienced, fit profile.
pub const ROUTE_DIFFICULTY_HARD: f64 = 25.0;
/// Stricter difficulty limit applied when experience or fitness is low.
pub const ROUTE_DIFFICULTY_HARD_STRICT: f64 = 15.0;
/// Experience level at or below which the strict difficulty limit applies.
pub const LOW_EXPERIENCE_LEVEL: u8 = 3;
/// Fitness level at or below which demanding routes add a warning.
pub const LOW_FITNESS_LEVEL: u8 = 3;

// ---- Forecast freshness ----

/// A forecast older than this is stale: warn the user to refresh when
/// they have signal. Applies to saved (offline) forecasts.
pub const FORECAST_MAX_AGE_HOURS: f64 = 3.0;
