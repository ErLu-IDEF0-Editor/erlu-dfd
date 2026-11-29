//! Optional millimetre drawing grid.
use crate::Point;

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Grid {
    pub enabled: bool,
    pub spacing: f64,
}
impl Default for Grid {
    fn default() -> Self {
        Self {
            enabled: false,
            spacing: 5.0,
        }
    }
}
impl Grid {
    pub fn snap(self, point: Point) -> Point {
        if !self.enabled || !self.spacing.is_finite() || self.spacing <= 0.0 {
            return point;
        }
        Point::new(
            (point.x / self.spacing).round() * self.spacing,
            (point.y / self.spacing).round() * self.spacing,
        )
    }
}
