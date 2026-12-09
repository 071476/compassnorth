use anyhow::Result;
use clap::Parser;
use cn_domain::{Route, Surface, UserProfile};
use cn_planner::{evaluate_time_window, PlanStatus};
use cn_risk::{assess_risk, RiskInput};
use cn_weather::get_forecast;

#[derive(Parser, Debug)]
#[command(
    name = "compassnorth",
    about = "Offline-first safety and decision copilot for outdoor activities"
)]
struct Args {
    #[arg(long)]
    latitude: f64,

    #[arg(long)]
    longitude: f64,

    #[arg(long)]
    distance_km: f64,

    #[arg(long)]
    elevation_gain_m: f64,

    #[arg(long)]
    hours_until_sunset: f64,

    #[arg(long)]
    water_liters: f64,
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();

    println!("Fetching live weather forecast...");

    let weather = get_forecast(args.latitude, args.longitude).await?;

    println!("Weather:");
    println!("  Temperature: {:.1} C", weather.temperature_c);
    println!("  Wind: {:.1} km/h", weather.wind_kmh);
    println!("  Precipitation: {:.1} mm", weather.precipitation_mm);
    println!(
        "  Precipitation probability: {:.0}%",
        weather.precipitation_probability
    );

    let route = Route {
        id: "user-route".into(),
        name: "User route".into(),
        distance_km: args.distance_km,
        elevation_gain_m: args.elevation_gain_m,
        surface: Surface::Dirt,
    };

    let profile = UserProfile::default_hiker();

    let plan = evaluate_time_window(&route, &profile, args.hours_until_sunset);

    let input = RiskInput {
        route,
        profile,
        temperature_c: weather.temperature_c,
        wind_kmh: weather.wind_kmh,
        precipitation_mm: weather.precipitation_mm,
        thunderstorm_probability: weather.precipitation_probability / 100.0,
        hours_until_sunset: args.hours_until_sunset,
        water_liters: args.water_liters,
    };

    let assessment = assess_risk(&input);

    println!();
    println!("Time window:");
    println!("  Estimated route time: {:.1} h", plan.estimated_hours);
    println!("  Daylight buffer: {:.1} h", plan.buffer_hours);
    let status = match plan.status {
        PlanStatus::Comfortable => "Comfortable",
        PlanStatus::Tight => "Tight",
        PlanStatus::NotEnough => "Not enough daylight",
    };
    println!("  Status: {}", status);

    println!();
    println!("Risk assessment:");
    println!("  Level: {:?}", assessment.level);
    println!("  Score: {}", assessment.score);
    println!("  Safe until: {}", assessment.safe_until);
    println!("  Reasons:");
    for reason in assessment.reasons {
        println!("    - {}", reason);
    }
    println!("  Recommendation:");
    println!("    {}", assessment.recommendation);

    Ok(())
}
