mod gpx;

use anyhow::{bail, Context, Result};
use clap::Parser;
use cn_domain::{Route, Surface, UserProfile};
use cn_planner::{evaluate_time_window, PlanStatus};
use cn_risk::{assess_risk, RiskInput};
use cn_terrain::analyze;
use cn_weather::get_forecast;

#[derive(Parser, Debug)]
#[command(
    name = "compassnorth",
    about = "Offline-first safety and decision copilot for outdoor activities"
)]
struct Args {
    /// GPX file with the route; distance and elevation are computed from it
    #[arg(long)]
    gpx: Option<String>,

    /// Route start latitude; defaults to the first GPX point
    #[arg(long)]
    latitude: Option<f64>,

    /// Route start longitude; defaults to the first GPX point
    #[arg(long)]
    longitude: Option<f64>,

    /// Manual distance when no --gpx is given
    #[arg(long)]
    distance_km: Option<f64>,

    /// Manual elevation gain when no --gpx is given
    #[arg(long)]
    elevation_gain_m: Option<f64>,

    /// Trail surface: paved | dirt | mixed | rocky | snow
    #[arg(long, default_value = "dirt")]
    surface: String,

    /// Daylight hours left before sunset
    #[arg(long)]
    hours_until_sunset: f64,

    /// Water carried in liters
    #[arg(long)]
    water_liters: f64,
}

fn parse_surface(name: &str) -> Result<Surface> {
    Ok(match name {
        "paved" => Surface::Paved,
        "dirt" => Surface::Dirt,
        "mixed" => Surface::Mixed,
        "rocky" => Surface::Rocky,
        "snow" => Surface::Snow,
        other => bail!("unknown surface: {other}"),
    })
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();
    let surface = parse_surface(&args.surface)?;

    let mut source = String::from("manual input");
    let mut gpx_start: Option<(f64, f64)> = None;

    let (distance_km, elevation_gain_m) = if let Some(path) = &args.gpx {
        let content = std::fs::read_to_string(path)
            .with_context(|| format!("cannot read GPX file {path}"))?;
        let points = gpx::parse_gpx(&content)?;
        let first = points.first().context("GPX file has no track points")?;
        gpx_start = Some((first.lat, first.lon));
        let stats = analyze(&points);
        source = format!(
            "GPX: {} track points, {:.0} m up, {:.0} m down",
            points.len(),
            stats.ascent_m,
            stats.descent_m
        );
        (stats.distance_km, stats.ascent_m)
    } else {
        (
            args.distance_km
                .context("--distance-km is required without --gpx")?,
            args.elevation_gain_m
                .context("--elevation-gain-m is required without --gpx")?,
        )
    };

    let (latitude, longitude) = match (args.latitude, args.longitude, gpx_start) {
        (Some(lat), Some(lon), _) => (lat, lon),
        (None, None, Some(start)) => start,
        _ => bail!("provide both --latitude and --longitude, or a --gpx file"),
    };

    println!("Fetching live weather forecast...");
    let weather = get_forecast(latitude, longitude).await?;

    let route = Route {
        id: "user-route".into(),
        name: "User route".into(),
        distance_km,
        elevation_gain_m,
        surface,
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
    println!("Route:");
    println!("  Distance: {:.2} km", distance_km);
    println!("  Elevation gain: {:.0} m", elevation_gain_m);
    println!("  Surface: {}", args.surface);
    println!("  Source: {}", source);

    println!();
    println!("Weather:");
    println!("  Temperature: {:.1} C", weather.temperature_c);
    println!("  Wind: {:.1} km/h", weather.wind_kmh);
    println!("  Precipitation: {:.1} mm", weather.precipitation_mm);
    println!(
        "  Precipitation probability: {:.0}%",
        weather.precipitation_probability
    );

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
    println!("  Daylight: {}", assessment.daylight_left);
    println!("  Reasons:");
    for reason in assessment.reasons {
        println!("    - {}", reason);
    }
    println!("  Recommendation:");
    println!("    {}", assessment.recommendation);

    Ok(())
}
