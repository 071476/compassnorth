use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserProfile {
    pub fitness_level: u8,
    pub experience_level: u8,
    pub average_pace_kmh: f64,
}

impl UserProfile {
    pub fn default_hiker() -> Self {
        Self {
            fitness_level: 5,
            experience_level: 5,
            average_pace_kmh: 4.5,
        }
    }
}
