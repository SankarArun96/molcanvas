//! Pure conversions from egui coordinates (points, top-left origin) to PyMOL.

pub const BUTTON_LEFT: i32 = 0;
pub const BUTTON_MIDDLE: i32 = 1;
pub const BUTTON_RIGHT: i32 = 2;
pub const WHEEL_UP: i32 = 3;
pub const WHEEL_DOWN: i32 = 4;

/// Viewport size in physical pixels, never below 1x1.
pub fn pixel_size(width: f32, height: f32, pixels_per_point: f32) -> (i32, i32) {
    let px = |v: f32| ((v * pixels_per_point).round() as i32).max(1);
    (px(width), px(height))
}

/// Pointer position to viewport pixels with a bottom-left origin.
pub fn to_pymol(pos: (f32, f32), top_left: (f32, f32), height: f32, ppp: f32) -> (i32, i32) {
    let x = (pos.0 - top_left.0) * ppp;
    let y = (top_left.1 + height - pos.1) * ppp;
    (x.round() as i32, y.round() as i32)
}

/// Bit values are cOrthoSHIFT/CTRL/ALT in layer1/Ortho.h.
pub fn modifiers(shift: bool, ctrl: bool, alt: bool) -> i32 {
    i32::from(shift) | (i32::from(ctrl) << 1) | (i32::from(alt) << 2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flips_y_and_removes_panel_offset() {
        assert_eq!(to_pymol((10.0, 20.0), (10.0, 20.0), 100.0, 1.0), (0, 100));
        assert_eq!(to_pymol((60.0, 120.0), (10.0, 20.0), 100.0, 1.0), (50, 0));
    }

    #[test]
    fn applies_dpi_scale() {
        assert_eq!(to_pymol((20.0, 45.0), (10.0, 20.0), 100.0, 1.5), (15, 113));
        assert_eq!(pixel_size(800.0, 600.0, 1.25), (1000, 750));
        assert_eq!(pixel_size(0.0, -4.0, 2.0), (1, 1));
    }

    #[test]
    fn modifier_bits() {
        assert_eq!(modifiers(false, false, false), 0);
        assert_eq!(modifiers(true, false, true), 5);
        assert_eq!(modifiers(false, true, false), 2);
    }
}
