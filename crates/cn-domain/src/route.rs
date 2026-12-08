use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Route {
    pub id: String,
    pub name: String,
    pub distance_km: f64,
    pub elevation_gain_m: f64,
    pub surface: Surface,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Surface {
    Paved,
    Dirt,
    Rocky,
    Snow,
    Mixed,
}

impl Route {
    pub fn difficulty_score(&self) -> f64 {
        let surface_weight = match self.surface {
            Surface::Paved => 1.0,
            Surface::Dirt => 1.2,
            Surface::Rocky => 1.5,
            Surface::Snow => 1.8,
            Surface::Mixed => 1.4,
        };

        (self.distance_km * 0.6
            + self.elevation_gain_m / 100.0 * 1.4)
            * surface_weight
    }
}
