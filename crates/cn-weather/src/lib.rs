use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WeatherForecast {
    pub temperature_c: f64,
    pub wind_kmh: f64,
    pub precipitation_mm: f64,
    pub precipitation_probability: f64,
}

fn read_value(hourly: &serde_json::Value, key: &str) -> Result<f64> {
    hourly[key][0]
        .as_f64()
        .ok_or_else(|| anyhow!("missing or null '{key}' in forecast response"))
}

pub fn parse_forecast(json: &serde_json::Value) -> Result<WeatherForecast> {
    let hourly = &json["hourly"];

    Ok(WeatherForecast {
        temperature_c: read_value(hourly, "temperature_2m")?,
        wind_kmh: read_value(hourly, "wind_speed_10m")?,
        precipitation_mm: read_value(hourly, "precipitation")?,
        precipitation_probability: read_value(hourly, "precipitation_probability")?,
    })
}

pub async fn get_forecast(latitude: f64, longitude: f64) -> Result<WeatherForecast> {
    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={latitude}&longitude={longitude}&hourly=temperature_2m,wind_speed_10m,precipitation,precipitation_probability&forecast_hours=1"
    );

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()?;

    let json: serde_json::Value = client
        .get(url)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;

    parse_forecast(&json)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_a_sample_response() {
        let sample = json!({
            "hourly": {
                "time": ["2026-12-08T18:00"],
                "temperature_2m": [12.5],
                "wind_speed_10m": [8.0],
                "precipitation": [0.2],
                "precipitation_probability": [30]
            }
        });

        let forecast = parse_forecast(&sample).unwrap();

        assert!((forecast.temperature_c - 12.5).abs() < 1e-9);
        assert!((forecast.wind_kmh - 8.0).abs() < 1e-9);
        assert!((forecast.precipitation_mm - 0.2).abs() < 1e-9);
        assert!((forecast.precipitation_probability - 30.0).abs() < 1e-9);
    }

    #[test]
    fn missing_field_is_an_error_not_zero() {
        let sample = json!({
            "hourly": {
                "temperature_2m": [12.5],
                "wind_speed_10m": [8.0],
                "precipitation": [0.2]
            }
        });

        let err = parse_forecast(&sample).unwrap_err().to_string();
        assert!(err.contains("precipitation_probability"));
    }

    #[test]
    fn null_value_is_an_error() {
        let sample = json!({
            "hourly": {
                "temperature_2m": [null],
                "wind_speed_10m": [8.0],
                "precipitation": [0.2],
                "precipitation_probability": [30]
            }
        });

        assert!(parse_forecast(&sample).is_err());
    }

    #[tokio::test]
    #[ignore = "requires network access to Open-Meteo"]
    async fn live_forecast_from_open_meteo() {
        let forecast = get_forecast(40.01499, -105.27055)
            .await
            .expect("Open-Meteo request should succeed");

        assert!(forecast.temperature_c > -100.0 && forecast.temperature_c < 100.0);
        assert!(forecast.wind_kmh >= 0.0);
        assert!(forecast.precipitation_mm >= 0.0);
        assert!((0.0..=100.0).contains(&forecast.precipitation_probability));
    }
}
