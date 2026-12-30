//! The shape of a donut slice, and whether the pointer is on it.

use egui::Pos2;

/// The shape of a donut slice, for hit-testing by angle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SliceShape {
    pub centre: Pos2,
    pub r_in: f32,
    pub r_out: f32,
    /// Radians, clockwise from 12 o'clock.
    pub a0: f32,
    pub a1: f32,
}

impl SliceShape {
    pub fn holds(&self, p: Pos2) -> bool {
        let d = p - self.centre;
        let r = d.length();
        if r < self.r_in || r > self.r_out {
            return false;
        }
        let mut ang = d.x.atan2(-d.y);
        if ang < 0.0 {
            ang += std::f32::consts::TAU;
        }
        // (a half donut starts before 12 o'clock)
        [ang, ang - std::f32::consts::TAU].iter().any(|a| *a >= self.a0 && *a <= self.a1)
    }
}
