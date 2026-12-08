use cn_domain::{Route, Surface, UserProfile};
use cn_risk::{assess_risk, RiskInput};
use clap::Parser;

#[derive(Parser)]
struct Args {
    #[arg(long, default_value = "18.4")]
    distance_km: f64,

    #[arg(long, default_value = "420")]
    elevation_gain_m: f64,

    #[arg(long, default_value = "28")]
    temperature_c: f64,

    #[arg(long, default_value = "18")]
    wind_kmh: f64,

    #[arg(long, default_value = "2")]
    precipitation_mm: f64,

    #[arg(long, default_value = "0.6")]
    thunderstorm_probability: f64,

    #[arg(long, default_value = "4")]
    hours_until_sunset: f64,

    #[arg(long, default_value = "2")]
    water_liters: f64,
}

fn main() {
    let args = Args::parse();

    let route = Route {
        id: "demo-route".into(),
        name: "Demo Trail".into(),
        distance_km: args.distance_km,
        elevation_gain_m: args.elevation_gain_m,
        surface: Surface::Dirt,
    };

    let profile = UserProfile::default_hiker();

    let input = RiskInput {
        route,
        profile,
        temperature_c: args.temperature_c,
        wind_kmh: args.wind_kmh,
        precipitation_mm: args.precipitation_mm,
        thunderstorm_probability: args.thunderstorm_probability,
        hours_until_sunset: args.hours_until_sunset,
        water_liters: args.water_liters,
    };

    let assessment = assess_risk(&input);

    println!("{}", serde_json::to_string_pretty(&assessment).unwrap());
}
