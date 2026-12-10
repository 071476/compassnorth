use serde::{Deserialize, Serialize};

/// Warm mid-layer recommended below this temperature.
pub const WARM_LAYER_C: f64 = 5.0;
/// Insulated gear recommended at or below freezing.
pub const FREEZING_C: f64 = 0.0;
/// Extreme cold kit at or below this temperature.
pub const EXTREME_COLD_C: f64 = -10.0;
/// Wind shell recommended when cool and breezy.
pub const WIND_SHELL_TEMP_C: f64 = 10.0;
pub const WIND_SHELL_KMH: f64 = 25.0;
/// Waterproofs recommended above this rain amount.
pub const RAIN_MM: f64 = 0.5;
/// Sun protection recommended above this temperature.
pub const HOT_C: f64 = 25.0;
/// Extra food and water treatment recommended beyond this duration.
pub const LONG_ROUTE_H: f64 = 4.0;
/// Trekking poles recommended above this total climb.
pub const BIG_CLIMB_M: f64 = 800.0;
/// Headlamp recommended when the daylight margin is under this.
pub const TIGHT_DAYLIGHT_BUFFER_H: f64 = 2.0;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GearRequest {
    /// Coldest temperature expected on the route.
    pub temperature_c: f64,
    /// Strongest wind expected on the route.
    pub wind_kmh: f64,
    /// Total precipitation expected during the outing, in mm.
    pub precipitation_mm: f64,
    /// Estimated time on the route, in hours.
    pub estimated_hours: f64,
    /// Total elevation gain of the route, in meters.
    pub elevation_gain_m: f64,
    /// Daylight margin after the outing, in hours.
    pub daylight_buffer_h: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Priority {
    Required,
    Recommended,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GearItem {
    pub name: String,
    pub priority: Priority,
    pub reason: String,
}

/// Produces the gear checklist for a route and its expected conditions.
///
/// The survival essentials are always present; conditions add the rest.
pub fn recommend(request: &GearRequest) -> Vec<GearItem> {
    let mut items = Vec::new();

    // The ten essentials: never negotiable.
    items.push(item(
        "Navigation: map and compass or GPS",
        Priority::Required,
        "Part of the ten essentials",
    ));
    items.push(item(
        "First aid kit",
        Priority::Required,
        "Part of the ten essentials",
    ));
    items.push(item(
        "Emergency shelter and whistle",
        Priority::Required,
        "Part of the ten essentials",
    ));

    if request.temperature_c <= WARM_LAYER_C {
        items.push(item(
            "Warm mid-layer (fleece or similar)",
            Priority::Recommended,
            "Cool temperatures on the route",
        ));
    }

    if request.temperature_c <= FREEZING_C {
        items.push(item(
            "Insulated jacket and thermal base layers",
            Priority::Required,
            "Freezing temperatures: hypothermia risk",
        ));
    }

    if request.temperature_c <= EXTREME_COLD_C {
        items.push(item(
            "Extreme cold kit: heavy gloves, face protection, spare socks",
            Priority::Required,
            "Extreme cold: exposed skin can freeze",
        ));
    }

    if request.temperature_c <= WIND_SHELL_TEMP_C && request.wind_kmh >= WIND_SHELL_KMH {
        items.push(item(
            "Windproof shell",
            Priority::Required,
            "Wind chill on exposed sections",
        ));
    }

    if request.precipitation_mm > RAIN_MM {
        items.push(item(
            "Waterproof jacket and pack cover",
            Priority::Required,
            "Rain expected during the outing",
        ));
    }

    if request.temperature_c >= HOT_C {
        items.push(item(
            "Sun protection: sunscreen, hat, sunglasses",
            Priority::Recommended,
            "Hot and sunny conditions",
        ));
        items.push(item(
            "Extra water capacity",
            Priority::Required,
            "Heat increases water needs",
        ));
    }

    if request.estimated_hours > LONG_ROUTE_H {
        items.push(item(
            "Extra food beyond the planned meal",
            Priority::Required,
            "Long day on the trail",
        ));
        items.push(item(
            "Water filter or purification tablets",
            Priority::Recommended,
            "Refill points may be needed",
        ));
    }

    if request.elevation_gain_m > BIG_CLIMB_M {
        items.push(item(
            "Trekking poles",
            Priority::Recommended,
            "Significant elevation gain",
        ));
    }

    if request.daylight_buffer_h < TIGHT_DAYLIGHT_BUFFER_H {
        items.push(item(
            "Headlamp with spare batteries",
            Priority::Required,
            "Limited daylight margin: carry a light in case you finish after dusk",
        ));
    }

    items
}

fn item(name: &str, priority: Priority, reason: &str) -> GearItem {
    GearItem {
        name: name.into(),
        priority,
        reason: reason.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mild_request() -> GearRequest {
        GearRequest {
            temperature_c: 18.0,
            wind_kmh: 10.0,
            precipitation_mm: 0.0,
            estimated_hours: 2.0,
            elevation_gain_m: 300.0,
            daylight_buffer_h: 4.0,
        }
    }

    fn has<'a>(items: &'a [GearItem], name: &str) -> Option<&'a GearItem> {
        items.iter().find(|i| i.name.contains(name))
    }

    #[test]
    fn ten_essentials_are_always_present() {
        let items = recommend(&mild_request());

        assert!(has(&items, "Navigation").is_some());
        assert!(has(&items, "First aid").is_some());
        assert!(has(&items, "Emergency shelter").is_some());
    }

    #[test]
    fn freezing_adds_insulated_jacket() {
        let mut request = mild_request();
        request.temperature_c = -5.0;

        let items = recommend(&request);

        let jacket = has(&items, "Insulated jacket").expect("jacket should be listed");
        assert_eq!(jacket.priority, Priority::Required);
    }

    #[test]
    fn extreme_cold_adds_extreme_kit() {
        let mut request = mild_request();
        request.temperature_c = -15.0;

        let items = recommend(&request);

        assert!(has(&items, "Extreme cold kit").is_some());
    }

    #[test]
    fn rain_adds_waterproofs() {
        let mut request = mild_request();
        request.precipitation_mm = 3.0;

        let items = recommend(&request);

        assert!(has(&items, "Waterproof jacket").is_some());
    }

    #[test]
    fn wind_chill_adds_windproof_shell() {
        let mut request = mild_request();
        request.temperature_c = 8.0;
        request.wind_kmh = 30.0;

        let items = recommend(&request);

        assert!(has(&items, "Windproof shell").is_some());
    }

    #[test]
    fn hot_day_adds_sun_protection_and_water() {
        let mut request = mild_request();
        request.temperature_c = 31.0;

        let items = recommend(&request);

        assert!(has(&items, "Sun protection").is_some());
        assert!(has(&items, "Extra water").is_some());
    }

    #[test]
    fn long_route_adds_food_and_filter() {
        let mut request = mild_request();
        request.estimated_hours = 7.0;

        let items = recommend(&request);

        assert!(has(&items, "Extra food").is_some());
        assert!(has(&items, "Water filter").is_some());
    }

    #[test]
    fn big_climb_adds_trekking_poles() {
        let mut request = mild_request();
        request.elevation_gain_m = 1200.0;

        let items = recommend(&request);

        assert!(has(&items, "Trekking poles").is_some());
    }

    #[test]
    fn tight_daylight_adds_headlamp() {
        let mut request = mild_request();
        request.daylight_buffer_h = 1.2;

        let items = recommend(&request);

        let lamp = has(&items, "Headlamp").expect("headlamp should be listed");
        assert_eq!(lamp.priority, Priority::Required);
    }

    #[test]
    fn mild_short_route_adds_only_essentials() {
        let items = recommend(&mild_request());

        assert_eq!(items.len(), 3);
    }
}
