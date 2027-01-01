//! The pictures of the mic trays. The symbols and their colours are those of MicTray 1.2.0.

use crate::mics::{Look, Mic, State};
use tiny_skia::{Color, FillRule, LineCap, LineJoin, Paint, PathBuilder, Pixmap, Stroke, Transform};

pub type Rgb = [u8; 3];

/// Of the symbol for an unknown state.
pub const GREY: Rgb = [0xbe, 0xc6, 0xd2];
const DARK: Rgb = [0x0f, 0x17, 0x22];
const WHITE: Rgb = [0xff; 3];

/// `None` for a picture.
pub fn colour(look: &Look) -> Option<Rgb> {
    Some(match look {
        Look::Green => [0x36, 0xec, 0x97],
        Look::Yellow => [0xff, 0xe3, 0x42],
        Look::White => WHITE,
        Look::Cyan => [0x52, 0xe7, 0xff],
        Look::Lavender => [0xcc, 0xa9, 0xff],
        Look::Red => [0xff, 0x5f, 0x66],
        Look::Own(colour) => *colour,
        Look::Picture(_) => return None,
    })
}

/// Of the symbol that it has in this state.
pub fn colour_of(mic: &Mic, state: State) -> Rgb {
    let look = match state {
        State::Live => &mic.live,
        State::Muted => &mic.muted,
        State::Unknown => return GREY,
    };
    colour(look).unwrap_or(GREY)
}

/// A disc with a microphone, a crossed out one or a question mark. `side` is in pixels and not 0.
pub fn symbol(state: State, colour: Rgb, side: u32) -> Pixmap {
    let mut to = Canvas { picture: Pixmap::new(side, side).unwrap(), scale: side as f32 / 64. };
    let ink = ink(colour);
    to.disc((32., 32.), 31., colour);
    if state == State::Unknown {
        let mut hook = PathBuilder::new();
        hook.move_to(22., 21.);
        hook.cubic_to(25., 4., 53., 15., 36., 29.);
        hook.quad_to(32., 32., 32., 37.);
        to.stroke(hook, 5., ink);
        to.disc((32., 48.), 4., ink);
        return to.picture;
    }
    to.line((32., 17.), (32., 28.), 16., ink);
    let mut holder = PathBuilder::new();
    holder.move_to(17., 28.);
    holder.cubic_to(17., 48., 47., 48., 47., 28.);
    to.stroke(holder, 5., ink);
    to.line((32., 43.), (32., 52.), 5., ink);
    to.line((24., 52.), (40., 52.), 5., ink);
    if state == State::Muted {
        to.line((14., 14.), (50., 50.), 12., colour);
        to.line((14., 14.), (50., 50.), 6., ink);
    }
    to.picture
}

/// Dark, or white on a dark colour.
fn ink(on: Rgb) -> Rgb {
    if luminance(on) < 0.2 { WHITE } else { DARK }
}

/// From 0 to 1, as WCAG defines it.
fn luminance(colour: Rgb) -> f32 {
    let [r, g, b] = colour.map(|part| {
        let part = part as f32 / 255.;
        if part <= 0.04045 { part / 12.92 } else { ((part + 0.055) / 1.055).powf(2.4) }
    });
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

struct Canvas {
    picture: Pixmap,
    /// Pixels for each unit of the drawing.
    scale: f32,
}

impl Canvas {
    fn disc(&mut self, (x, y): (f32, f32), radius: f32, colour: Rgb) {
        let disc = PathBuilder::from_circle(x, y, radius).unwrap();
        let scale = Transform::from_scale(self.scale, self.scale);
        self.picture.fill_path(&disc, &paint(colour), FillRule::Winding, scale, None);
    }

    fn line(&mut self, from: (f32, f32), to: (f32, f32), width: f32, colour: Rgb) {
        let mut line = PathBuilder::new();
        line.move_to(from.0, from.1);
        line.line_to(to.0, to.1);
        self.stroke(line, width, colour);
    }

    fn stroke(&mut self, path: PathBuilder, width: f32, colour: Rgb) {
        let stroke = Stroke { width, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Default::default() };
        let scale = Transform::from_scale(self.scale, self.scale);
        self.picture.stroke_path(&path.finish().unwrap(), &paint(colour), &stroke, scale, None);
    }
}

fn paint([r, g, b]: Rgb) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color(Color::from_rgba8(r, g, b, 255));
    paint
}

#[cfg(test)]
mod tests {
    use super::*;

    const STATES: [State; 3] = [State::Live, State::Muted, State::Unknown];
    /// Of an icon in the tray, from 100% to 300%.
    const SIDES: [u32; 6] = [16, 20, 24, 32, 40, 48];

    /// Which pixels are nearer to the ink than to the colour: what is left without colours.
    fn shape(state: State, colour: Rgb, side: u32) -> Vec<bool> {
        let middle = (luminance(colour) + luminance(ink(colour))) / 2.;
        let dark = luminance(ink(colour)) < middle;
        let pixels = symbol(state, colour, side).pixels().to_vec();
        let is_ink = |pixel: &tiny_skia::PremultipliedColorU8| {
            let light = luminance([pixel.red(), pixel.green(), pixel.blue()]);
            pixel.alpha() == 255 && (light < middle) == dark
        };
        pixels.iter().map(is_ink).collect()
    }

    #[test]
    fn the_symbols_differ_without_colour() {
        for colour in [GREY, WHITE, [0; 3], [0xff, 0x5f, 0x66]] {
            for side in SIDES {
                let shapes = STATES.map(|state| shape(state, colour, side));
                for (a, b) in [(0, 1), (0, 2), (1, 2)] {
                    let other = shapes[a].iter().zip(&shapes[b]).filter(|(a, b)| a != b).count();
                    let part = other as f32 / (side * side) as f32;
                    // At 16 pixels, 5% are 13 of them.
                    assert!(part > 0.05, "{:?} and {:?}, {side}: {part}", STATES[a], STATES[b]);
                }
            }
        }
    }

    #[test]
    fn the_ink_is_readable_on_every_colour() {
        let steps = || (0..=255).step_by(15);
        for colour in steps().flat_map(|r| steps().flat_map(move |g| steps().map(move |b| [r, g, b]))) {
            let (a, b) = (luminance(colour), luminance(ink(colour)));
            let contrast = (a.max(b) + 0.05) / (a.min(b) + 0.05);
            // WCAG asks for 3 for symbols.
            assert!(contrast > 4., "{colour:?}: {contrast}");
        }
        assert_eq!([ink(WHITE), ink([0; 3])], [DARK, WHITE]);
    }

    #[test]
    fn a_symbol_fills_its_size_and_has_transparent_corners() {
        for side in SIDES {
            for state in STATES {
                let picture = symbol(state, GREY, side);
                assert_eq!((picture.width(), picture.height()), (side, side));
                let alpha = |x, y| picture.pixel(x, y).unwrap().alpha();
                let end = side - 1;
                assert_eq!([alpha(0, 0), alpha(end, 0), alpha(0, end), alpha(end, end)], [0; 4]);
                // The disc leaves less than a pixel at the edges.
                let middle = side / 2;
                assert_eq!(
                    [alpha(middle, 1), alpha(1, middle), alpha(middle, end - 1), alpha(end - 1, middle)],
                    [255; 4]
                );
            }
        }
    }

    #[test]
    fn only_a_picture_has_no_colour() {
        for (look, name) in Look::COLOURS {
            assert!(colour(&look).is_some(), "{name}");
        }
        assert_eq!(colour(&Look::Own([1, 2, 3])), Some([1, 2, 3]));
        assert_eq!(colour(&Look::Picture("picture-1.png".into())), None);
    }
}
