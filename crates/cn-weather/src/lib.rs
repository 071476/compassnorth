use anyhow::{Context, Result, anyhow, bail};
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
    /// Local sunset time for the current day, e.g. "2026-12-08T16:12".
    pub sunset: String,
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

/// Hours from `now_local` until `sunset_local`.
///
/// Both are local ISO times ("YYYY-MM-DDTHH:MM") in the same timezone,
/// as returned by Open-Meteo with `timezone=auto`. Returns 0.0 when the
/// sunset has already passed. A malformed time is an error, never a
/// silent zero.
pub fn hours_until_sunset(now_local: &str, sunset_local: &str) -> Result<f64> {
    let now_min = minutes_of_day(now_local)?;
    let sunset_min = minutes_of_day(sunset_local)?;
    Ok(((sunset_min - now_min) as f64 / 60.0).max(0.0))
}

fn minutes_of_day(time: &str) -> Result<i64> {
    let (_, clock) = time
        .split_once('T')
        .ok_or_else(|| anyhow!("bad local time: {time}"))?;
    let (hour, minute) = clock
        .split_once(':')
        .ok_or_else(|| anyhow!("bad local time: {time}"))?;
    let hour: i64 = hour
        .parse()
        .with_context(|| format!("bad local time: {time}"))?;
    let minute: i64 = minute
        .parse()
        .with_context(|| format!("bad local time: {time}"))?;
    Ok(hour * 60 + minute)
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
    let sunset = json["daily"]["sunset"][0]
        .as_str()
        .ok_or_else(|| anyhow!("missing or null 'daily.sunset' in forecast response"))?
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

    Ok(WeatherOutlook { now, sunset, hours })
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
        "https://api.open-meteo.com/v1/forecast?latitude={latitude}&longitude={longitude}&hourly=temperature_2m,wind_speed_10m,precipitation,precipitation_probability&daily=sunset&current=temperature_2m&timezone=auto&forecast_days=2"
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

/// Hours elapsed between the forecast timestamp and the reference time.
///
/// Both are local ISO times ("YYYY-MM-DDTHH:MM") in the same timezone.
/// A reference time before the forecast clamps to 0.0. Malformed or
/// out-of-range input is an error, never a silent zero.
pub fn forecast_age_h(forecast_time: &str, now: &str) -> Result<f64> {
    let forecast_min = absolute_minutes(forecast_time)?;
    let now_min = absolute_minutes(now)?;
    Ok(((now_min - forecast_min) as f64 / 60.0).max(0.0))
}

/// Minutes since 1970-01-01T00:00 for a "YYYY-MM-DDTHH:MM" local time.
fn absolute_minutes(time: &str) -> Result<i64> {
    let (date, clock) = time
        .split_once('T')
        .ok_or_else(|| anyhow!("bad local time: {time}"))?;
    let mut ymd = date.split('-');
    let year = parse_part(ymd.next(), time, 1..=9999)?;
    let month = parse_part(ymd.next(), time, 1..=12)?;
    let day = parse_part(ymd.next(), time, 1..=31)?;
    let mut hm = clock.split(':');
    let hour = parse_part(hm.next(), time, 0..=23)?;
    let minute = parse_part(hm.next(), time, 0..=59)?;

    Ok(days_from_civil(year, month, day) * 24 * 60 + hour * 60 + minute)
}

fn parse_part(part: Option<&str>, time: &str, range: std::ops::RangeInclusive<i64>) -> Result<i64> {
    let value: i64 = part
        .ok_or_else(|| anyhow!("bad local time: {time}"))?
        .parse()
        .with_context(|| format!("bad local time: {time}"))?;
    if !range.contains(&value) {
        bail!("bad local time: {time}");
    }
    Ok(value)
}

/// Days since 1970-01-01 for a proleptic Gregorian date (Howard Hinnant).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

#[cfg(test)]
mod forecast_age_tests {
    use super::*;

    fn age(a: &str, b: &str) -> f64 {
        forecast_age_h(a, b).unwrap()
    }

    #[test]
    fn age_within_the_same_day() {
        assert!((age("2026-12-08T09:00", "2026-12-08T12:00") - 3.0).abs() < 1e-9);
    }

    #[test]
    fn age_crosses_midnight() {
        assert!((age("2026-12-08T23:00", "2026-12-09T01:30") - 2.5).abs() < 1e-9);
    }

    #[test]
    fn age_crosses_month_boundary() {
        assert!((age("2026-11-30T23:00", "2026-12-01T01:00") - 2.0).abs() < 1e-9);
    }

    #[test]
    fn age_crosses_year_boundary() {
        assert!((age("2026-12-31T23:00", "2027-01-01T01:00") - 2.0).abs() < 1e-9);
    }

    #[test]
    fn age_spans_a_leap_day() {
        assert!((age("2028-02-28T12:00", "2028-03-01T12:00") - 48.0).abs() < 1e-9);
    }

    #[test]
    fn age_spans_february_in_a_common_year() {
        assert!((age("2027-02-28T12:00", "2027-03-01T12:00") - 24.0).abs() < 1e-9);
    }

    #[test]
    fn reference_before_forecast_clamps_to_zero() {
        assert_eq!(age("2026-12-08T15:00", "2026-12-08T14:00"), 0.0);
    }

    #[test]
    fn malformed_reference_is_an_error() {
        assert!(forecast_age_h("2026-12-08T12:00", "tomorrow").is_err());
    }

    #[test]
    fn out_of_range_fields_are_errors() {
        for bad in [
            "2026-13-08T12:00",
            "2026-12-00T12:00",
            "2026-12-08T24:00",
            "2026-12-08T12:60",
        ] {
            assert!(forecast_age_h(bad, "2026-12-08T12:00").is_err(), "{bad}");
        }
    }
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
            "daily": { "sunset": ["2026-12-08T22:12"] },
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
        assert_eq!(outlook.sunset, "2026-12-08T22:12");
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

    #[test]
    fn hours_until_sunset_is_computed() {
        let hours = hours_until_sunset("2026-12-08T12:00", "2026-12-08T16:12").unwrap();
        assert!((hours - 4.2).abs() < 1e-9);
    }

    #[test]
    fn after_sunset_is_zero_hours() {
        let hours = hours_until_sunset("2026-12-08T17:00", "2026-12-08T16:12").unwrap();
        assert_eq!(hours, 0.0);
    }

    #[test]
    fn at_sunset_is_zero_hours() {
        let hours = hours_until_sunset("2026-12-08T16:12", "2026-12-08T16:12").unwrap();
        assert_eq!(hours, 0.0);
    }

    #[test]
    fn malformed_time_is_an_error() {
        assert!(hours_until_sunset("noon", "2026-12-08T16:12").is_err());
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

    #[tokio::test]
    #[ignore = "requires network access to Open-Meteo"]
    async fn live_outlook_from_open_meteo() {
        let outlook = get_outlook(51.4142, -116.1750)
            .await
            .expect("Open-Meteo request should succeed");

        assert!(outlook.sunset.contains('T'));
        assert!(!outlook.hours.is_empty());
    }
}
