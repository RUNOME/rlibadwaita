//! The standard background, a drawing of dunes in flat colors that is sharp on every screen.

use std::f32::consts::{PI, TAU};

use rtk::{Canvas, Color, Point, Rect};

use crate::ColorScheme;

const LAYERS: usize = 5;
/// The width of the straight pieces that a ridge is drawn with, in units of the screen.
const STEP: f32 = 4.0;

/// A regular up and down, with its height as a share of the picture and its count over the width.
struct Wave {
    height: f32,
    count: f32,
    /// Where the wave starts, as an angle.
    start: f32,
}

/// The upper edge of a dune, where the large wave has sharp crests like sand in the wind.
struct Ridge {
    /// How far down the ridge is, as a share of the picture.
    depth: f32,
    crests: Wave,
    ripples: Wave,
}

const fn wave(height: f32, count: f32, start: f32) -> Wave {
    Wave { height, count, start }
}

const RIDGES: [Ridge; LAYERS] = [
    Ridge {
        depth: 0.60,
        crests: wave(0.088, 0.9, 0.6),
        ripples: wave(0.012, 2.3, 1.0),
    },
    Ridge {
        depth: 0.67,
        crests: wave(0.096, 1.1, 2.9),
        ripples: wave(0.014, 2.9, 0.2),
    },
    Ridge {
        depth: 0.75,
        crests: wave(0.104, 0.8, 5.0),
        ripples: wave(0.012, 2.1, 2.6),
    },
    Ridge {
        depth: 0.84,
        crests: wave(0.096, 1.2, 1.5),
        ripples: wave(0.012, 2.6, 4.0),
    },
    Ridge {
        depth: 0.93,
        crests: wave(0.080, 0.9, 3.9),
        ripples: wave(0.010, 2.0, 5.5),
    },
];

struct Colors {
    sky: u32,
    sun: u32,
    /// From the farthest dune to the nearest.
    layers: [u32; LAYERS],
}

const DAY: Colors = Colors {
    sky: 0xf1_e2_d3,
    sun: 0xd9_69_2b,
    layers: [0xe3_b5_93, 0xd6_9a_70, 0xc6_7d_4f, 0xae_62_37, 0x8f_4c_28],
};
const NIGHT: Colors = Colors {
    sky: 0x1c_16_14,
    sun: 0xc4_54_1a,
    layers: [0x4a_2a_1c, 0x3d_23_1a, 0x31_1d_17, 0x26_18_14, 0x1c_13_11],
};

impl Ridge {
    /// Returns how far down the ridge is at a place from the left edge at 0 to the right edge at 1.
    fn at(&self, place: f32) -> f32 {
        let Wave { height, count, start } = self.crests;
        let crest = height * (1.0 - (PI * count * place + start).sin().abs());
        let Wave { height, count, start } = self.ripples;
        let ripple = height * (TAU * count * place + start).sin();
        self.depth - crest - ripple
    }

    fn draw(&self, canvas: &mut Canvas, area: Rect, color: Color) {
        let steps = (area.width / STEP).ceil().max(1.0);
        let point = |step: u32| {
            let place = step as f32 / steps;
            Point::new(area.x + area.width * place, area.y + area.height * self.at(place))
        };
        let below = [
            Point::new(area.right(), area.bottom()),
            Point::new(area.x, area.bottom()),
        ];
        let shape: Vec<Point> = (0..=steps as u32).map(point).chain(below).collect();
        canvas.fill_shape(&shape, color);
    }
}

/// Fills an area with the dunes, by day for the light style and at night for the dark one.
pub fn draw_dunes(canvas: &mut Canvas, area: Rect, scheme: ColorScheme) {
    /// Shares of the picture, where the farthest dune covers the lower part of the sun.
    const SUN: Point = Point::new(0.68, 0.49);
    const SUN_RADIUS: f32 = 0.13;
    let colors = match scheme {
        ColorScheme::Light => DAY,
        ColorScheme::Dark => NIGHT,
    };
    canvas.fill(area, Color::from_rgb(colors.sky));
    let sun = Point::new(area.x + area.width * SUN.x, area.y + area.height * SUN.y);
    canvas.fill_circle(sun, area.height * SUN_RADIUS, Color::from_rgb(colors.sun));
    for (ridge, color) in RIDGES.iter().zip(colors.layers) {
        ridge.draw(canvas, area, Color::from_rgb(color));
    }
}

#[cfg(test)]
mod tests {
    use rtk::Size;

    use super::*;

    #[test]
    fn nearer_dunes_are_lower_and_none_leaves_the_picture() {
        for place in [0.0, 0.25, 0.5, 0.75, 1.0] {
            let depths = RIDGES.each_ref().map(|ridge| ridge.at(place));
            assert!(depths.iter().all(|depth| (0.4..1.0).contains(depth)), "{depths:?}");
            assert!(depths[0] < depths[LAYERS - 1]);
        }
    }

    #[test]
    fn day_and_night_are_drawn_to_the_corners() {
        let size = Size::new(64.0, 36.0);
        for (scheme, colors) in [(ColorScheme::Light, DAY), (ColorScheme::Dark, NIGHT)] {
            let mut canvas = Canvas::new(size, 1.0);
            draw_dunes(&mut canvas, Rect::from_size(size), scheme);
            let pixels = canvas.pixels();
            let color = |pixel: &[u8]| u32::from_be_bytes([0, pixel[0], pixel[1], pixel[2]]);
            assert_eq!(color(&pixels[..4]), colors.sky);
            assert_eq!(color(&pixels[pixels.len() - 4..]), colors.layers[LAYERS - 1]);
        }
    }
}
