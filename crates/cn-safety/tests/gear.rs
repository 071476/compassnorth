use cn_safety::{GearItem, GearRequest, Priority, recommend};

fn base_request() -> GearRequest {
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
fn exactly_four_hours_does_not_require_extra_food() {
    let mut request = base_request();
    request.estimated_hours = 4.0;

    let items = recommend(&request);

    assert!(has(&items, "Extra food").is_none());
}

#[test]
fn just_over_four_hours_requires_extra_food() {
    let mut request = base_request();
    request.estimated_hours = 4.1;

    let items = recommend(&request);

    let food = has(&items, "Extra food").expect("food should be listed");
    assert_eq!(food.priority, Priority::Required);
}
