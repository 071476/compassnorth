use anyhow::Result;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WeatherForecast {
    pub temperature_c: f64,
    pub wind_kmh: f64,
    pub precipitation_mm: f64,
    pub precipitation_probability: f64,
}

pub async fn get_forecast(
    latitude: f64,
    longitude: f64,
) -> Result<WeatherForecast> {
    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={latitude}&longitude={longitude}&hourly=temperature_2m,wind_speed_10m,precipitation,precipitation_probability&forecast_hours=1"
    );

    let response = reqwest::get(url).await?;
    let json: serde_json::Value = response.json().await?;

    let hourly = &json["hourly"];

    Ok(WeatherForecast {
        temperature_c: hourly["temperature_2m"][0]
            .as_f64()
            .unwrap_or(0.0),
        wind_kmh: hourly["wind_speed_10m"][0]
            .as_f64()
            .unwrap_or(0.0),
        precipitation_mm: hourly["precipitation"][0]
            .as_f64()
            .unwrap_or(0.0),
        precipitation_probability: hourly["precipitation_probability"][0]
            .as_f64()
            .unwrap_or(0.0),
    })
}
#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn parses_forecast_from_open_meteo() {
        let forecast = get_forecast(40.01499, -105.27055)
            .await
            .expect("Open-Meteo request should succeed");

        assert!(forecast.temperature_c > -100.0);
        assert!(forecast.temperature_c < 100.0);
        assert!(forecast.wind_kmh >= 0.0);
        assert!(forecast.precipitation_mm >= 0.0);
        assert!(forecast.precipitation_probability >= 0.0);
        assert!(forecast.precipitation_probability <= 100.0);
    }
}
