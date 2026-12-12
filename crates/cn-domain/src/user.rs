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

    /// How fast this profile moves compared with the average hiker.
    /// Fitness 5 is neutral (1.0); lower is slower, higher is faster.
    /// Clamped to [0.75, 1.25] so extreme input cannot distort the model.
    pub fn speed_factor(&self) -> f64 {
        (0.75 + f64::from(self.fitness_level) / 20.0).clamp(0.75, 1.25)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_hiker_is_neutral() {
        assert_eq!(UserProfile::default_hiker().speed_factor(), 1.0);
    }

    #[test]
    fn speed_factor_scales_with_fitness() {
        let mut p = UserProfile::default_hiker();
        p.fitness_level = 2;
        assert!((p.speed_factor() - 0.85).abs() < 1e-9);
        p.fitness_level = 8;
        assert!((p.speed_factor() - 1.15).abs() < 1e-9);
    }

    #[test]
    fn speed_factor_is_clamped() {
        let mut p = UserProfile::default_hiker();
        p.fitness_level = 0;
        assert_eq!(p.speed_factor(), 0.75);
        p.fitness_level = 255;
        assert_eq!(p.speed_factor(), 1.25);
    }
}
