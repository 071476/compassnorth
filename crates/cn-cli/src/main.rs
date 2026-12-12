mod gpx;
mod output;

use anyhow::{Context, Result, bail};
use clap::Parser;
use cn_domain::{Route, Surface, UserProfile};
use cn_planner::{PlanStatus, evaluate_time_window};
use cn_risk::{HourlyConditions, RiskInput, assess_risk};
use cn_terrain::analyze;
use cn_weather::get_outlook;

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

    /// Hours of daylight left; computed from the forecast sunset when omitted
    #[arg(long)]
    hours_until_sunset: Option<f64>,

    /// Use a saved forecast file (JSON) instead of fetching live weather
    #[arg(long)]
    weather_json: Option<String>,

    /// Local time of the analysis ("YYYY-MM-DDTHH:MM", forecast timezone).
    /// Enables the forecast-age check; when omitted the age is 0.
    #[arg(long)]
    now: Option<String>,

    /// Water carried in liters
    #[arg(long)]
    water_liters: f64,

    /// Print the analysis as JSON instead of text
    #[arg(long)]
    json: bool,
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

fn hour_label(time: &str) -> &str {
    time.split('T').nth(1).unwrap_or(time)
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

    let outlook = if let Some(path) = &args.weather_json {
        let content = std::fs::read_to_string(path)
            .with_context(|| format!("cannot read weather file {path}"))?;
        let json: serde_json::Value = serde_json::from_str(&content)
            .with_context(|| format!("weather file {path} is not valid JSON"))?;
        cn_weather::parse_outlook(&json)?
    } else {
        let (latitude, longitude) = match (args.latitude, args.longitude, gpx_start) {
            (Some(lat), Some(lon), _) => (lat, lon),
            (None, None, Some(start)) => start,
            _ => bail!("provide both --latitude and --longitude, or a --gpx file"),
        };
        eprintln!("Fetching live weather forecast...");
        get_outlook(latitude, longitude).await?
    };

    let hours_until_sunset = match args.hours_until_sunset {
        Some(hours) => hours,
        None => cn_weather::hours_until_sunset(&outlook.now, &outlook.sunset)?,
    };

    let route = Route {
        id: "user-route".into(),
        name: "User route".into(),
        distance_km,
        elevation_gain_m,
        surface,
    };

    let profile = UserProfile::default_hiker();

    let plan = evaluate_time_window(&route, &profile, hours_until_sunset);

    let window = outlook.window(plan.estimated_hours);
    let now = window
        .first()
        .or(outlook.hours.first())
        .context("forecast returned no hours")?;

    let hourly_conditions: Vec<HourlyConditions> = window
        .iter()
        .map(|h| HourlyConditions {
            hour_label: hour_label(&h.time).to_string(),
            temperature_c: h.temperature_c,
            wind_kmh: h.wind_kmh,
            precipitation_mm: h.precipitation_mm,
            precipitation_probability: h.precipitation_probability,
        })
        .collect();

    let forecast_age_h = match &args.now {
        Some(reference) => cn_weather::forecast_age_h(&outlook.now, reference)?,
        None => 0.0,
    };

    let input = RiskInput {
        route,
        profile,
        temperature_c: now.temperature_c,
        wind_kmh: now.wind_kmh,
        precipitation_mm: now.precipitation_mm,
        thunderstorm_probability: now.precipitation_probability / 100.0,
        hours_until_sunset,
        water_liters: args.water_liters,
        outlook: hourly_conditions,
        forecast_age_h,
    };

    let assessment = assess_risk(&input);

    let coldest = window
        .iter()
        .map(|h| h.temperature_c)
        .fold(now.temperature_c, f64::min);
    let windiest = window
        .iter()
        .map(|h| h.wind_kmh)
        .fold(now.wind_kmh, f64::max);
    let rain_total: f64 = window.iter().map(|h| h.precipitation_mm).sum();

    let gear = cn_safety::recommend(&cn_safety::GearRequest {
        temperature_c: coldest,
        wind_kmh: windiest,
        precipitation_mm: rain_total,
        estimated_hours: plan.estimated_hours,
        elevation_gain_m,
        daylight_buffer_h: plan.buffer_hours,
    });

    if args.json {
        let report = output::Report {
            schema_version: output::SCHEMA_VERSION,
            route: output::RouteOut {
                distance_km,
                elevation_gain_m,
                surface: args.surface.clone(),
                source,
            },
            weather_now: output::HourOut {
                time: hour_label(&now.time).to_string(),
                temperature_c: now.temperature_c,
                wind_kmh: now.wind_kmh,
                precipitation_mm: now.precipitation_mm,
                precipitation_probability_pct: now.precipitation_probability,
            },
            outlook: window
                .iter()
                .map(|h| output::HourOut {
                    time: hour_label(&h.time).to_string(),
                    temperature_c: h.temperature_c,
                    wind_kmh: h.wind_kmh,
                    precipitation_mm: h.precipitation_mm,
                    precipitation_probability_pct: h.precipitation_probability,
                })
                .collect(),
            forecast: output::ForecastAgeOut::new(
                forecast_age_h,
                forecast_age_h > cn_domain::thresholds::FORECAST_MAX_AGE_HOURS,
            ),
            time_window: output::TimeWindowOut {
                sunset: hour_label(&outlook.sunset).to_string(),
                estimated_hours: plan.estimated_hours,
                margin_hours: plan.buffer_hours,
                status: output::status_name(plan.status),
            },
            risk: output::RiskOut {
                level: output::level_name(assessment.level),
                score: assessment.score,
                hours_until_sunset,
                reasons: assessment.reasons,
                recommendation: assessment.recommendation,
            },
            gear: gear
                .iter()
                .map(|g| output::GearOut {
                    name: g.name.to_string(),
                    reason: g.reason.to_string(),
                    priority: output::priority_name(&g.priority),
                })
                .collect(),
        };
        println!("{}", serde_json::to_string_pretty(&report)?);
        return Ok(());
    }

    println!();
    if forecast_age_h > cn_domain::thresholds::FORECAST_MAX_AGE_HOURS {
        println!(
            "Note: forecast is {:.1} h old; refresh when you have signal",
            forecast_age_h
        );
        println!();
    }

    println!("Route:");
    println!("  Distance: {:.2} km", distance_km);
    println!("  Elevation gain: {:.0} m", elevation_gain_m);
    println!("  Surface: {}", args.surface);
    println!("  Source: {}", source);

    println!();
    println!("Weather now:");
    println!("  Temperature: {:.1} C", now.temperature_c);
    println!("  Wind: {:.1} km/h", now.wind_kmh);
    println!("  Precipitation: {:.1} mm", now.precipitation_mm);
    println!(
        "  Precipitation probability: {:.0}%",
        now.precipitation_probability
    );

    println!();
    println!("Outlook ({:.1} h on the trail):", plan.estimated_hours);
    println!("  Time     Temp      Wind        Rain%   Rain");
    for h in &window {
        println!(
            "  {:<8} {:>5.1} C   {:>5.1} km/h   {:>3.0}%   {:.1} mm",
            hour_label(&h.time),
            h.temperature_c,
            h.wind_kmh,
            h.precipitation_probability,
            h.precipitation_mm
        );
    }

    println!();
    println!("Time window:");
    println!("  Sunset: {} local", hour_label(&outlook.sunset));
    println!("  Estimated route time: {:.1} h", plan.estimated_hours);
    println!(
        "  Daylight margin after the route: {:.1} h",
        plan.buffer_hours
    );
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
    println!("  Daylight: {}", assessment.time_before_sunset);
    println!("  Reasons:");
    for reason in assessment.reasons {
        println!("    - {}", reason);
    }
    println!("  Recommendation:");
    println!("    {}", assessment.recommendation);

    println!();
    println!("Recommended gear:");
    for g in &gear {
        let mark = match g.priority {
            cn_safety::Priority::Required => "REQUIRED",
            cn_safety::Priority::Recommended => "RECOMMENDED",
        };
        println!("  [{mark}] {} ({})", g.name, g.reason);
    }

    Ok(())
}
