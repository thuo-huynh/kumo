//! Shapes with smooth edges, on pixels in memory: GDI has none, and its text goes on top.

use crate::look::{Look, Rgb};

/// Rows from the top, `0x00RRGGBB`, as a 32-bit DIB has them.
#[derive(Clone)]
pub struct Canvas {
    pub width: i32,
    pub height: i32,
    pub pixels: Vec<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Box2 {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

pub fn pack([r, g, b]: Rgb) -> u32 {
    u32::from_be_bytes([0, r, g, b])
}

fn unpack(pixel: u32) -> Rgb {
    let [_, r, g, b] = pixel.to_be_bytes();
    [r, g, b]
}

/// How far a point is outside a box with round corners; negative inside.
fn outside(px: f32, py: f32, b: Box2, radius: f32) -> f32 {
    let radius = radius.min(b.w / 2.0).min(b.h / 2.0);
    let dx = (px - (b.x + b.w / 2.0)).abs() - (b.w / 2.0 - radius);
    let dy = (py - (b.y + b.h / 2.0)).abs() - (b.h / 2.0 - radius);
    dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - radius
}

impl Canvas {
    pub fn new(width: i32, height: i32, colour: Rgb) -> Self {
        Self {
            width,
            height,
            pixels: vec![pack(colour); (width * height) as usize],
        }
    }

    /// Paints where `cover` says, from 0 for not at all to 1.
    fn paint(&mut self, area: Box2, colour: Rgb, alpha: f32, cover: impl Fn(f32, f32) -> f32) {
        let left = (area.x.floor() as i32 - 1).max(0);
        let right = ((area.x + area.w).ceil() as i32 + 1).min(self.width);
        let top = (area.y.floor() as i32 - 1).max(0);
        let bottom = ((area.y + area.h).ceil() as i32 + 1).min(self.height);
        for y in top..bottom {
            for x in left..right {
                let share = cover(x as f32 + 0.5, y as f32 + 0.5).clamp(0.0, 1.0) * alpha;
                if share > 0.0 {
                    let pixel = &mut self.pixels[(y * self.width + x) as usize];
                    *pixel = pack(crate::look::mix(colour, share, unpack(*pixel)));
                }
            }
        }
    }

    pub fn fill(&mut self, b: Box2, radius: f32, colour: Rgb, alpha: f32) {
        self.paint(b, colour, alpha, |x, y| 0.5 - outside(x, y, b, radius));
    }

    /// A line of this width along the inside of the box.
    pub fn stroke(&mut self, b: Box2, radius: f32, width: f32, colour: Rgb, alpha: f32) {
        self.paint(b, colour, alpha, |x, y| {
            let d = outside(x, y, b, radius);
            (0.5 - d).min(d + width + 0.5)
        });
    }

    /// A line with round ends.
    pub fn line(&mut self, from: (f32, f32), to: (f32, f32), width: f32, colour: Rgb) {
        let half = width / 2.0;
        let area = Box2 {
            x: from.0.min(to.0) - half,
            y: from.1.min(to.1) - half,
            w: (from.0 - to.0).abs() + width,
            h: (from.1 - to.1).abs() + width,
        };
        let (vx, vy) = (to.0 - from.0, to.1 - from.1);
        let long = (vx * vx + vy * vy).max(0.0001);
        self.paint(area, colour, 1.0, |x, y| {
            let along = (((x - from.0) * vx + (y - from.1) * vy) / long).clamp(0.0, 1.0);
            0.5 + half - (x - from.0 - vx * along).hypot(y - from.1 - vy * along)
        });
    }

    /// The part at `(x, y)`, which has to lie within.
    pub fn part(&self, x: i32, y: i32, width: i32, height: i32) -> Canvas {
        let mut pixels = Vec::with_capacity((width * height).max(0) as usize);
        for row in y..y + height {
            for column in x..x + width {
                let inside = (0..self.width).contains(&column) && (0..self.height).contains(&row);
                pixels.push(if inside {
                    self.pixels[(row * self.width + column) as usize]
                } else {
                    0
                });
            }
        }
        Canvas {
            width,
            height,
            pixels,
        }
    }
}

/// A little unevenness, the same every time, so that a slow gradient shows no steps.
fn grain(x: i32, y: i32) -> f32 {
    let n = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77);
    let n = (n ^ (n >> 15)).wrapping_mul(0x2C1B_3C6D);
    ((n >> 16) & 0xff) as f32 / 255.0 - 0.5
}

/// The Theme's background with a glow in two corners, as on Kumo's own window.
pub fn backdrop(width: i32, height: i32, look: &Look) -> Canvas {
    let mut canvas = Canvas::new(width, height, look.background);
    if look.glow1 == look.background && look.glow2 == look.background {
        return canvas;
    }
    let (w, h) = (width as f32, height as f32);
    // 1 at the middle of a glow, 0 from its edge on.
    let glow = |x: f32, y: f32, cx: f32, cy: f32, rx: f32, ry: f32| {
        let t = (1.0 - ((x - cx) / rx).hypot((y - cy) / ry) / 0.74).clamp(0.0, 1.0);
        t * (2.0 - t) * 0.5 + t * 0.5
    };
    for y in 0..height {
        for x in 0..width {
            let (fx, fy) = (x as f32, y as f32);
            let one = glow(fx, fy, w * 0.92, 0.0, w * 0.8, h * 0.8);
            let two = glow(fx, fy, 0.0, h * 1.04, w * 0.7, h * 0.76);
            let noise = grain(x, y);
            canvas.pixels[(y * width + x) as usize] = pack(std::array::from_fn(|i| {
                let ground = look.background[i] as f32;
                let c = ground
                    + (look.glow1[i] as f32 - ground) * one
                    + (look.glow2[i] as f32 - ground) * two;
                (c + noise).round().clamp(0.0, 255.0) as u8
            }));
        }
    }
    canvas
}

/// Kumo's mark (`assets/brand/kumo-mark.svg`), its left edge and top at `(x, y)`, this wide.
pub fn mark(canvas: &mut Canvas, x: f32, y: f32, width: f32, colour: Rgb) {
    const BARS: [(f32, f32); 5] = [
        (316.0, 44.0),
        (286.0, 74.0),
        (252.0, 108.0),
        (214.0, 146.0),
        (170.0, 190.0),
    ];
    const LEFT: f32 = 60.0;
    const TOP: f32 = 164.0;
    let s = width / (454.0 - LEFT);
    let at = |bx: f32, by: f32, w: f32, h: f32| Box2 {
        x: x + (bx - LEFT) * s,
        y: y + (by - TOP) * s,
        w: w * s,
        h: h * s,
    };
    for (i, (top, height)) in BARS.into_iter().enumerate() {
        canvas.fill(
            at(LEFT + 33.0 * i as f32, top, 20.0, height),
            10.0 * s,
            colour,
            1.0,
        );
    }
    // One shape, so that no seam shows between its parts.
    let (big, small, foot) = (
        at(225.0, 164.0, 196.0, 196.0),
        at(342.0, 248.0, 112.0, 112.0),
        at(225.0, 262.0, 98.0, 98.0),
    );
    canvas.paint(at(225.0, 164.0, 229.0, 196.0), colour, 1.0, |px, py| {
        let d = outside(px, py, big, 98.0 * s)
            .min(outside(px, py, small, 56.0 * s))
            .min(outside(px, py, foot, 0.0));
        0.5 - d
    });
}

/// How tall the mark is at this width.
pub fn mark_height(width: f32) -> f32 {
    width * 196.0 / 394.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::look::{PAPER, VOLT};

    #[test]
    fn a_glow_in_each_corner_and_the_plain_background_between() {
        let canvas = backdrop(520, 400, &VOLT);
        let at = |x: i32, y: i32| unpack(canvas.pixels[(y * 520 + x) as usize]);
        let near = |a: Rgb, b: Rgb| a.iter().zip(b).all(|(&a, b)| a.abs_diff(b) <= 3);
        assert!(near(at(478, 0), VOLT.glow1), "{:?}", at(478, 0));
        assert!(near(at(260, 390), VOLT.background) && near(at(20, 20), VOLT.background));
        assert!(!near(at(0, 399), VOLT.background));
        let plain = Look {
            glow1: PAPER.background,
            glow2: PAPER.background,
            ..PAPER
        };
        assert!(backdrop(50, 50, &plain)
            .pixels
            .iter()
            .all(|&p| p == pack(PAPER.background)));
    }

    #[test]
    fn shapes_stay_in_the_canvas_and_have_smooth_edges() {
        let mut canvas = Canvas::new(20, 20, [0; 3]);
        canvas.fill(
            Box2 {
                x: -5.0,
                y: -5.0,
                w: 100.0,
                h: 10.5,
            },
            0.0,
            [255; 3],
            1.0,
        );
        let row = |y: i32| unpack(canvas.pixels[(y * 20 + 10) as usize])[0];
        assert_eq!((row(0), row(4), row(6)), (255, 255, 0));
        assert!((120..136).contains(&row(5)), "{}", row(5));
        assert_eq!(canvas.part(18, 18, 4, 4).pixels.len(), 16);
    }

    #[test]
    fn the_mark_is_as_wide_and_tall_as_asked() {
        let mut canvas = Canvas::new(220, 120, [0; 3]);
        mark(&mut canvas, 10.0, 10.0, 200.0, [255; 3]);
        let lit = |x: i32, y: i32| canvas.pixels[(y * 220 + x) as usize] != 0;
        let columns: Vec<i32> = (0..220).filter(|&x| (0..120).any(|y| lit(x, y))).collect();
        let rows: Vec<i32> = (0..120).filter(|&y| (0..220).any(|x| lit(x, y))).collect();
        assert_eq!((columns[0], *columns.last().unwrap()), (10, 209));
        assert_eq!(rows[0], 10);
        assert!((*rows.last().unwrap() as f32 - (10.0 + mark_height(200.0))).abs() <= 1.0);
    }
}
