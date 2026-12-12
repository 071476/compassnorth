use std::process::Command;

fn fixture(name: &str) -> String {
    format!("{}/../../tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"))
}

fn run(args: &[&str]) -> (String, bool) {
    let output = Command::new(env!("CARGO_BIN_EXE_cn-cli"))
        .args(args)
        .output()
        .expect("cli binary should run");
    let mut text = String::from_utf8_lossy(&output.stdout).to_string();
    text.push_str(&String::from_utf8_lossy(&output.stderr));
    (text, output.status.success())
}

#[test]
fn calm_weather_gives_low_risk() {
    let (out, ok) = run(&[
        "--gpx",
        &fixture("lake-louise.gpx"),
        "--water-liters",
        "2",
        "--weather-json",
        &fixture("weather-calm.json"),
    ]);

    assert!(ok, "output: {out}");
    assert!(out.contains("Level: Low"));
    assert!(out.contains("Proceed with the planned route"));
}

#[test]
fn storm_is_named_with_the_hour() {
    let (out, ok) = run(&[
        "--distance-km",
        "10",
        "--elevation-gain-m",
        "400",
        "--water-liters",
        "1.5",
        "--weather-json",
        &fixture("weather-storm.json"),
    ]);

    assert!(ok, "output: {out}");
    assert!(out.contains("Severe storm expected around 15:00"));
    assert!(out.contains("Waterproof jacket") && out.contains("Level: High"));
}

#[test]
fn gpx_route_is_analyzed_and_sunset_is_computed() {
    let (out, ok) = run(&[
        "--gpx",
        &fixture("lake-louise.gpx"),
        "--water-liters",
        "2",
        "--weather-json",
        &fixture("weather-calm.json"),
    ]);

    assert!(ok, "output: {out}");
    assert!(out.contains("Distance: 2.04 km"));
    assert!(out.contains("Elevation gain: 220 m"));
    assert!(out.contains("Sunset: 16:12 local"));
    assert!(out.contains("4 h 12 min until sunset"));
}

#[test]
fn hours_until_sunset_override_still_works() {
    let (out, ok) = run(&[
        "--gpx",
        &fixture("lake-louise.gpx"),
        "--water-liters",
        "2",
        "--hours-until-sunset",
        "0.5",
        "--weather-json",
        &fixture("weather-calm.json"),
    ]);

    assert!(ok, "output: {out}");
    assert!(out.contains("0 h 30 min until sunset"));
    assert!(out.contains("Not enough daylight"));
}

#[test]
fn missing_route_input_fails_with_a_clear_error() {
    let (out, ok) = run(&[
        "--water-liters",
        "2",
        "--weather-json",
        &fixture("weather-calm.json"),
    ]);

    assert!(!ok);
    assert!(out.contains("--distance-km is required"));
}

#[test]
fn missing_weather_file_fails_with_a_clear_error() {
    let (out, ok) = run(&[
        "--gpx",
        &fixture("lake-louise.gpx"),
        "--water-liters",
        "2",
        "--weather-json",
        "no-such-file.json",
    ]);

    assert!(!ok);
    assert!(out.contains("cannot read weather file"));
}

#[test]
fn json_output_carries_the_storm_verdict() {
    let (out, ok) = run(&[
        "--distance-km",
        "10",
        "--elevation-gain-m",
        "400",
        "--water-liters",
        "1.5",
        "--weather-json",
        &fixture("weather-storm.json"),
        "--json",
    ]);

    assert!(ok, "output: {out}");
    let report: serde_json::Value =
        serde_json::from_str(&out).expect("output should be valid JSON");

    assert_eq!(report["schema_version"].as_u64(), Some(2));
    assert_eq!(report["risk"]["level"].as_str(), Some("high"));
    assert_eq!(report["time_window"]["status"].as_str(), Some("tight"));
    assert_eq!(report["route"]["distance_km"].as_f64(), Some(10.0));
    assert_eq!(report["route"]["surface"].as_str(), Some("dirt"));

    let hours = report["risk"]["hours_until_sunset"].as_f64().unwrap();
    assert!((hours - 4.2).abs() < 1e-9, "got {hours}");

    let outlook = report["outlook"].as_array().expect("outlook list");
    assert_eq!(
        outlook.last().unwrap()["time"].as_str(),
        Some("15:00"),
        "the storm hour should be last in the window"
    );

    let gear = report["gear"].as_array().expect("gear list");
    assert!(
        gear.iter()
            .any(|g| g["name"].as_str().unwrap_or("").contains("Headlamp")
                && g["priority"].as_str() == Some("required"))
    );
}

#[test]
fn json_output_for_gpx_route_has_terrain_and_sunset() {
    let (out, ok) = run(&[
        "--gpx",
        &fixture("lake-louise.gpx"),
        "--water-liters",
        "2",
        "--weather-json",
        &fixture("weather-calm.json"),
        "--json",
    ]);

    assert!(ok, "output: {out}");
    let report: serde_json::Value =
        serde_json::from_str(&out).expect("output should be valid JSON");

    assert_eq!(report["risk"]["level"].as_str(), Some("low"));
    assert_eq!(
        report["time_window"]["status"].as_str(),
        Some("comfortable")
    );
    assert_eq!(report["time_window"]["sunset"].as_str(), Some("16:12"));
    assert_eq!(report["weather_now"]["time"].as_str(), Some("12:00"));

    let distance = report["route"]["distance_km"].as_f64().unwrap();
    assert!((distance - 2.04).abs() < 0.01, "got {distance}");
    assert_eq!(report["route"]["elevation_gain_m"].as_f64(), Some(220.0));
}

fn run_split(args: &[&str]) -> (String, String, bool) {
    let output = Command::new(env!("CARGO_BIN_EXE_cn-cli"))
        .args(args)
        .output()
        .expect("cli binary should run");
    (
        String::from_utf8_lossy(&output.stdout).to_string(),
        String::from_utf8_lossy(&output.stderr).to_string(),
        output.status.success(),
    )
}

#[test]
fn json_storm_report_matches_the_text_analysis() {
    let (stdout, stderr, ok) = run_split(&[
        "--distance-km",
        "10",
        "--elevation-gain-m",
        "400",
        "--water-liters",
        "1.5",
        "--weather-json",
        &fixture("weather-storm.json"),
        "--json",
    ]);

    assert!(ok, "stderr: {stderr}");
    let report: serde_json::Value =
        serde_json::from_str(&stdout).expect("stdout should be valid JSON");

    assert_eq!(report["schema_version"], 2);
    assert_eq!(report["risk"]["level"], "high");
    assert_eq!(report["time_window"]["status"], "tight");
    assert_eq!(report["outlook"].as_array().unwrap().len(), 4);

    let reasons = report["risk"]["reasons"].as_array().unwrap();
    assert!(reasons.iter().any(|r| {
        r.as_str()
            .unwrap()
            .contains("Severe storm expected around 15:00")
    }));

    let gear = report["gear"].as_array().unwrap();
    assert!(gear.iter().any(|g| {
        g["name"].as_str().unwrap().contains("Headlamp") && g["priority"] == "required"
    }));
}

#[test]
fn json_report_has_exactly_the_documented_top_level_keys() {
    let (stdout, stderr, ok) = run_split(&[
        "--gpx",
        &fixture("lake-louise.gpx"),
        "--water-liters",
        "2",
        "--weather-json",
        &fixture("weather-calm.json"),
        "--json",
    ]);

    assert!(ok, "stderr: {stderr}");
    assert!(stderr.is_empty(), "stderr must stay clean: {stderr}");
    let report: serde_json::Value =
        serde_json::from_str(&stdout).expect("stdout should be valid JSON");

    let mut keys: Vec<&str> = report
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        [
            "forecast",
            "gear",
            "outlook",
            "risk",
            "route",
            "schema_version",
            "time_window",
            "weather_now"
        ]
    );
    assert_eq!(report["risk"]["level"], "low");
}

#[test]
fn json_mode_prints_nothing_on_stdout_when_it_fails() {
    let (stdout, stderr, ok) = run_split(&[
        "--distance-km",
        "10",
        "--elevation-gain-m",
        "400",
        "--water-liters",
        "1.5",
        "--weather-json",
        &fixture("does-not-exist.json"),
        "--json",
    ]);

    assert!(!ok);
    assert!(stdout.is_empty(), "no partial JSON on failure: {stdout}");
    assert!(stderr.contains("cannot read weather file"));
}

#[test]
fn stale_forecast_is_flagged_in_the_json_report() {
    let (stdout, stderr, ok) = run_split(&[
        "--distance-km",
        "10",
        "--elevation-gain-m",
        "400",
        "--water-liters",
        "1.5",
        "--weather-json",
        &fixture("weather-storm.json"),
        "--now",
        "2026-12-08T18:00",
        "--json",
    ]);

    assert!(ok, "stderr: {stderr}");
    let report: serde_json::Value =
        serde_json::from_str(&stdout).expect("stdout should be valid JSON");

    assert_eq!(report["forecast"]["age_hours"].as_f64(), Some(6.0));
    assert_eq!(report["forecast"]["stale"].as_bool(), Some(true));

    let reasons = report["risk"]["reasons"].as_array().unwrap();
    assert!(
        reasons
            .iter()
            .any(|r| r.as_str().unwrap().contains("h old"))
    );
}

#[test]
fn fresh_forecast_reports_no_staleness() {
    let (stdout, stderr, ok) = run_split(&[
        "--gpx",
        &fixture("lake-louise.gpx"),
        "--water-liters",
        "2",
        "--weather-json",
        &fixture("weather-calm.json"),
        "--json",
    ]);

    assert!(ok, "stderr: {stderr}");
    let report: serde_json::Value =
        serde_json::from_str(&stdout).expect("stdout should be valid JSON");

    assert_eq!(report["forecast"]["age_hours"].as_f64(), Some(0.0));
    assert_eq!(report["forecast"]["stale"].as_bool(), Some(false));
}

#[test]
fn malformed_now_fails_without_stdout() {
    let (stdout, stderr, ok) = run_split(&[
        "--distance-km",
        "10",
        "--elevation-gain-m",
        "400",
        "--water-liters",
        "1.5",
        "--weather-json",
        &fixture("weather-calm.json"),
        "--now",
        "tomorrow",
        "--json",
    ]);

    assert!(!ok);
    assert!(stdout.is_empty(), "stdout: {stdout}");
    assert!(stderr.contains("bad local time"), "stderr: {stderr}");
}
