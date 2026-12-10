use anyhow::{Result, anyhow, bail};
use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WeatherForecast {
    pub temperature_c: f64,
    pub wind_kmh: f64,
    pub precipitation_mm: f64,
    pub precipitation_probability: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HourlyForecast {
    pub time: String,
    pub temperature_c: f64,
    pub wind_kmh: f64,
    pub precipitation_mm: f64,
    pub precipitation_probability: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WeatherOutlook {
    /// Local time at the forecast location, e.g. "2026-12-08T18:15".
    pub now: String,
    pub hours: Vec<HourlyForecast>,
}

impl WeatherOutlook {
    /// The forecast hours covering the next `duration_hours` from now.
    pub fn window(&self, duration_hours: f64) -> Vec<HourlyForecast> {
        let count = duration_hours.ceil().max(1.0) as usize;
        let now_key = hour_key(&self.now);
        let start = self
            .hours
            .iter()
            .position(|h| hour_key(&h.time) >= now_key)
            .unwrap_or(0);
        self.hours.iter().skip(start).take(count).cloned().collect()
    }
}

/// Truncates an ISO local time to its hour: "2026-12-08T18:15" -> "2026-12-08T18".
fn hour_key(time: &str) -> &str {
    let end = time.len().min(13);
    &time[..end]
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

fn series(hourly: &serde_json::Value, key: &str) -> Result<Vec<f64>> {
    let arr = hourly[key]
        .as_array()
        .ok_or_else(|| anyhow!("missing or null '{key}' in forecast response"))?;
    arr.iter()
        .map(|v| {
            v.as_f64()
                .ok_or_else(|| anyhow!("missing or null '{key}' in forecast response"))
        })
        .collect()
}

fn time_series(hourly: &serde_json::Value) -> Result<Vec<String>> {
    let arr = hourly["time"]
        .as_array()
        .ok_or_else(|| anyhow!("missing or null 'time' in forecast response"))?;
    arr.iter()
        .map(|v| {
            v.as_str()
                .map(str::to_string)
                .ok_or_else(|| anyhow!("missing or null 'time' in forecast response"))
        })
        .collect()
}

pub fn parse_outlook(json: &serde_json::Value) -> Result<WeatherOutlook> {
    let hourly = &json["hourly"];

    let times = time_series(hourly)?;
    let temps = series(hourly, "temperature_2m")?;
    let winds = series(hourly, "wind_speed_10m")?;
    let precip = series(hourly, "precipitation")?;
    let probs = series(hourly, "precipitation_probability")?;

    let now = json["current"]["time"]
        .as_str()
        .ok_or_else(|| anyhow!("missing or null 'current.time' in forecast response"))?
        .to_string();

    let n = times.len();
    if temps.len() != n || winds.len() != n || precip.len() != n || probs.len() != n {
        bail!("hourly series have different lengths");
    }

    let hours = times
        .into_iter()
        .zip(temps)
        .zip(winds)
        .zip(precip)
        .zip(probs)
        .map(
            |((((time, temperature_c), wind_kmh), precipitation_mm), precipitation_probability)| {
                HourlyForecast {
                    time,
                    temperature_c,
                    wind_kmh,
                    precipitation_mm,
                    precipitation_probability,
                }
            },
        )
        .collect();

    Ok(WeatherOutlook { now, hours })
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

pub async fn get_outlook(latitude: f64, longitude: f64) -> Result<WeatherOutlook> {
    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={latitude}&longitude={longitude}&hourly=temperature_2m,wind_speed_10m,precipitation,precipitation_probability&current=temperature_2m&timezone=auto&forecast_days=2"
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

    parse_outlook(&json)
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
                "time": ["2026-12-08T18:00"],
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
                "time": ["2026-12-08T18:00"],
                "temperature_2m": [null],
                "wind_speed_10m": [8.0],
                "precipitation": [0.2],
                "precipitation_probability": [30]
            }
        });

        assert!(parse_forecast(&sample).is_err());
    }

    fn multi_hour_sample() -> serde_json::Value {
        json!({
            "current": { "time": "2026-12-08T18:15" },
            "hourly": {
                "time": ["2026-12-08T17:00", "2026-12-08T18:00", "2026-12-08T19:00", "2026-12-08T20:00"],
                "temperature_2m": [13.0, 12.5, 11.0, 9.5],
                "wind_speed_10m": [8.0, 8.0, 10.0, 12.0],
                "precipitation": [0.0, 0.2, 0.0, 1.5],
                "precipitation_probability": [20, 30, 20, 80]
            }
        })
    }

    #[test]
    fn parses_multi_hour_outlook() {
        let outlook = parse_outlook(&multi_hour_sample()).unwrap();

        assert_eq!(outlook.now, "2026-12-08T18:15");
        assert_eq!(outlook.hours.len(), 4);
        assert!((outlook.hours[3].precipitation_probability - 80.0).abs() < 1e-9);
    }

    #[test]
    fn window_starts_at_the_current_hour() {
        let outlook = parse_outlook(&multi_hour_sample()).unwrap();
        let window = outlook.window(2.0);

        assert_eq!(window.len(), 2);
        assert_eq!(window[0].time, "2026-12-08T18:00");
        assert_eq!(window[1].time, "2026-12-08T19:00");
    }

    #[test]
    fn window_is_at_least_one_hour() {
        let outlook = parse_outlook(&multi_hour_sample()).unwrap();
        assert_eq!(outlook.window(0.0).len(), 1);
    }

    #[test]
    fn outlook_null_is_an_error() {
        let mut sample = multi_hour_sample();
        sample["hourly"]["temperature_2m"][1] = json!(null);
        assert!(parse_outlook(&sample).is_err());
    }

    #[test]
    fn mismatched_series_are_an_error() {
        let mut sample = multi_hour_sample();
        sample["hourly"]["wind_speed_10m"] = json!([8.0]);
        let err = parse_outlook(&sample).unwrap_err().to_string();
        assert!(err.contains("different lengths"));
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
