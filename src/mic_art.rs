//! The pictures of the mic trays. The symbols, their colours and the overlay are those of MicTray 1.2.0.

use crate::mics::{Look, Mic, State};
use tiny_skia::{Color, FillRule, LineCap, LineJoin, Paint, PathBuilder, Pixmap, PixmapPaint, Stroke, Transform};
use windows::Win32::Foundation::{RECT, SIZE};
use windows::Win32::Graphics::Gdi::*;
use windows::core::{Error, Result, w};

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

/// Of an overlay with one mic tray, in units of its drawing.
pub const WIDTH: f32 = 154.;
pub const HEIGHT: f32 = 44.;
/// With a long name.
const MAX_WIDTH: f32 = 280.;
/// Where the text begins, and what stays free behind it for the corner.
const LEFT: f32 = 45.;
const RIGHT: f32 = 25.;

/// What an overlay says. `name`: of what it is linked to, if there are several mic trays.
pub fn words(name: Option<&str>, state: State) -> (&str, String) {
    match (name, state) {
        (None, State::Unknown) => ("", "Unknown".into()),
        (name, state) => (name.unwrap_or("Mic"), format!(" {}", state.word().to_lowercase())),
    }
}

/// The size of an overlay in pixels, the same for all its states. `scale`: pixels for each unit.
pub fn overlay_size(name: Option<&str>, scale: f32) -> Result<(u32, u32)> {
    let mut width = WIDTH;
    if let Some(name) = name {
        // The longest of the words.
        let text = name.to_owned() + &words(Some(name), State::Unknown).1;
        width = (LEFT + Font::new(scale)?.width(&text) as f32 / scale + RIGHT).clamp(WIDTH, MAX_WIDTH);
    }
    Ok(((width * scale).round() as u32, (HEIGHT * scale).round() as u32))
}

pub fn overlay(name: Option<&str>, state: State, colour: Rgb, scale: f32) -> Result<Pixmap> {
    let (width, height) = overlay_size(name, scale)?;
    let mut to = Canvas { picture: Pixmap::new(width, height).ok_or_else(Error::empty)?, scale };
    let right = width as f32 / scale;
    let edge = rounded(1., 1., right - 1., HEIGHT - 1., 12.);
    let units = Transform::from_scale(scale, scale);
    to.picture.fill_path(&edge, &paint([0x16, 0x1a, 0x23]), FillRule::Winding, units, None);
    let stroke = Stroke { width: 1., ..Default::default() };
    to.picture.stroke_path(&edge, &paint([0x4c, 0x56, 0x66]), &stroke, units, None);
    let side = (28. * scale).round() as u32;
    let (x, y) = ((10. * scale).round() as i32, (height as i32 - side as i32) / 2);
    let mark = symbol(state, colour, side);
    to.picture.draw_pixmap(x, y, mark.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
    // The corner with which its size is changed.
    for n in [0., 4., 8.] {
        to.line((right - 23. + n, 34.), (right - 11., 22. + n), 1.65, [0xa5, 0xb4, 0xc8]);
    }
    let room = RECT {
        left: (LEFT * scale).round() as i32,
        top: 0,
        right: ((right - RIGHT) * scale).ceil() as i32,
        bottom: height as i32,
    };
    let (name, rest) = words(name, state);
    Font::new(scale)?.write(name, &rest, room, &mut to.picture)?;
    Ok(to.picture)
}

fn rounded(left: f32, top: f32, right: f32, bottom: f32, radius: f32) -> tiny_skia::Path {
    let mut edge = PathBuilder::new();
    edge.move_to(left + radius, top);
    edge.line_to(right - radius, top);
    edge.quad_to(right, top, right, top + radius);
    edge.line_to(right, bottom - radius);
    edge.quad_to(right, bottom, right - radius, bottom);
    edge.line_to(left + radius, bottom);
    edge.quad_to(left, bottom, left, bottom - radius);
    edge.line_to(left, top + radius);
    edge.quad_to(left, top, left + radius, top);
    edge.close();
    edge.finish().unwrap()
}

/// Windows' own text, because it finds letters of every script. It is written larger and made smaller again: Windows bends
/// small letters to whole pixels.
struct Font {
    dc: HDC,
    font: HFONT,
    /// How many times larger.
    times: i32,
}

impl Font {
    fn new(scale: f32) -> Result<Self> {
        // SAFETY: both are deleted in `drop`.
        unsafe {
            let dc = CreateCompatibleDC(None);
            if dc.is_invalid() {
                return Err(Error::from_thread());
            }
            let times = if scale < 2. { 4 } else { 2 };
            // 10.875 points.
            let size = -(14.5 * scale * times as f32).round() as i32;
            let (weight, smooth) = (FW_SEMIBOLD.0 as i32, ANTIALIASED_QUALITY);
            let (set, out, clip) = (DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS);
            let font = CreateFontW(size, 0, 0, 0, weight, 0, 0, 0, set, out, clip, smooth, 0, w!("Segoe UI Semibold"));
            SelectObject(dc, font.into());
            SetTextColor(dc, windows::Win32::Foundation::COLORREF(0xffffff));
            SetBkMode(dc, TRANSPARENT);
            Ok(Self { dc, font, times })
        }
    }

    /// In pixels.
    fn width(&self, text: &str) -> i32 {
        let text: Vec<u16> = text.encode_utf16().collect();
        let mut size = SIZE::default();
        // SAFETY: Windows writes one size.
        unsafe { _ = GetTextExtentPoint32W(self.dc, &text, &mut size) };
        (size.cx + self.times - 1) / self.times
    }

    /// Both together in white, in the middle of the height. If there is no room, the name is cut.
    fn write(&self, name: &str, rest: &str, room: RECT, to: &mut Pixmap) -> Result<()> {
        let mut text = format!("{name}{rest}");
        let mut letters = name.chars();
        while self.width(&text) > room.right - room.left && letters.next_back().is_some() {
            text = format!("{}…{rest}", letters.as_str().trim_end());
        }
        let mut text: Vec<u16> = text.encode_utf16().collect();
        let times = self.times;
        let (width, height) = ((room.right - room.left) as u32, (room.bottom - room.top) as u32);
        let mut drawn = Pixmap::new(width * times as u32, height * times as u32).ok_or_else(Error::empty)?;
        let mut area = RECT { left: 0, top: 0, right: drawn.width() as i32, bottom: drawn.height() as i32 };
        // SAFETY: the bitmap is as large as `drawn`, whose bytes Windows fills, and is deleted after that.
        unsafe {
            let bitmap = bitmap(&drawn)?;
            let before = SelectObject(self.dc, bitmap.into());
            DrawTextW(self.dc, &mut text, &mut area, DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX);
            let (mut info, lines) = (info(&drawn), drawn.height());
            let bytes = Some(drawn.data_mut().as_mut_ptr().cast());
            SelectObject(self.dc, before);
            let read = GetDIBits(self.dc, bitmap, 0, lines, bytes, &mut info, DIB_RGB_COLORS);
            _ = DeleteObject(bitmap.into());
            if read == 0 {
                return Err(Error::from_thread());
            }
        }
        // White on black says how much of each pixel the letters cover.
        let covered = drawn.data().as_chunks::<4>().0;
        let (times, row, line) = (times as usize, drawn.width() as usize, to.width() as usize);
        let pixels = to.data_mut().as_chunks_mut::<4>().0;
        for y in 0..height as usize {
            for x in 0..width as usize {
                let parts = (0..times * times).map(|i| (y * times + i / times) * row + x * times + i % times);
                let covered = parts.map(|i| covered[i][1] as usize).sum::<usize>() / (times * times);
                let pixel = &mut pixels[(room.top as usize + y) * line + room.left as usize + x];
                for part in &mut pixel[..3] {
                    *part += ((255 - *part as usize) * covered / 255) as u8;
                }
            }
        }
        Ok(())
    }
}

impl Drop for Font {
    fn drop(&mut self) {
        // SAFETY: nothing else has them.
        unsafe {
            _ = DeleteDC(self.dc);
            _ = DeleteObject(self.font.into());
        }
    }
}

/// From the top down, 32 bits for each pixel.
fn info(picture: &Pixmap) -> BITMAPINFO {
    BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: picture.width() as i32,
            biHeight: -(picture.height() as i32),
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        },
        ..Default::default()
    }
}

/// As Windows wants it for icons and overlays. The caller has to delete it.
pub fn bitmap(picture: &Pixmap) -> Result<HBITMAP> {
    // Blue first.
    let pixels: Vec<u8> = picture.data().as_chunks::<4>().0.iter().flat_map(|[r, g, b, a]| [*b, *g, *r, *a]).collect();
    // SAFETY: `bits` has room for exactly `pixels`.
    unsafe {
        let mut bits = std::ptr::null_mut();
        let bitmap = CreateDIBSection(None, &info(picture), DIB_RGB_COLORS, &mut bits, None, 0)?;
        std::ptr::copy_nonoverlapping(pixels.as_ptr(), bits.cast(), pixels.len());
        Ok(bitmap)
    }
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

    const GREEN: Rgb = [0x36, 0xec, 0x97];

    /// The columns with something as bright as the text, right of the symbol.
    fn text_columns(picture: &Pixmap, scale: f32) -> Vec<u32> {
        let from = (42. * scale) as u32;
        let bright = |x: &u32| {
            (0..picture.height()).any(|y| {
                let pixel = picture.pixel(*x, y).unwrap();
                pixel.red() > 240 && pixel.green() > 240 && pixel.blue() > 240
            })
        };
        (from..picture.width()).filter(bright).collect()
    }

    #[test]
    fn an_overlay_says_the_state() {
        for (name, state, text) in [
            (None, State::Muted, "Mic muted"),
            (None, State::Live, "Mic live"),
            (None, State::Unknown, "Unknown"),
            (Some("Voice"), State::Muted, "Voice muted"),
            (Some("Voice"), State::Live, "Voice live"),
            (Some("Voice"), State::Unknown, "Voice unknown"),
        ] {
            let (name, rest) = words(name, state);
            assert_eq!(format!("{name}{rest}"), text);
        }
    }

    #[test]
    fn an_overlay_is_as_large_as_in_mictray() {
        for (scale, size) in [(1., (154, 44)), (1.25, (193, 55)), (0.6, (92, 26)), (3.75, (578, 165))] {
            assert_eq!(overlay_size(None, scale).unwrap(), size);
            for state in STATES {
                let picture = overlay(None, state, GREEN, scale).unwrap();
                assert_eq!((picture.width(), picture.height()), size);
            }
        }
    }

    #[test]
    fn every_name_stays_within_the_edges() {
        let long = "A very long name of a strip that nobody can read at once".to_owned();
        for name in ["Mic", "Voice of the game", &long, &"麦克风".repeat(12), "麦克风"] {
            for scale in [0.6, 1., 1.25, 3.] {
                let size = overlay_size(Some(name), scale).unwrap();
                assert!(size.0 as f32 <= (MAX_WIDTH * scale).round() && size.0 as f32 >= (WIDTH * scale).floor());
                for state in STATES {
                    let picture = overlay(Some(name), state, GREEN, scale).unwrap();
                    assert_eq!((picture.width(), picture.height()), size, "the size does not change with the state");
                    let columns = text_columns(&picture, scale);
                    let (first, last) = (columns[0] as f32 / scale, *columns.last().unwrap() as f32 / scale);
                    let end = size.0 as f32 / scale - 23.;
                    assert!(first >= 44. && last <= end, "{name}, {state:?}, {scale}: {first} to {last}, not {end}");
                }
            }
        }
        let widths = ["PC", "Voice of the game", &long].map(|name| overlay_size(Some(name), 1.).unwrap().0);
        assert!(widths[0] == 154 && widths[1] > 154 && widths[2] == 280, "{widths:?}");
    }

    #[test]
    fn a_cut_name_keeps_the_state() {
        // If the end were cut instead, all of them would look alike.
        let long = "A very long name of a strip that nobody can read at once";
        let right_half = |state| {
            let picture = overlay(Some(long), state, GREEN, 1.).unwrap();
            let pixel = |i: u32| picture.pixel(160 + i % 95, i / 95).unwrap();
            (0..95 * 44).map(|i| pixel(i).green() > 128).collect::<Vec<_>>()
        };
        let [live, muted, unknown] = STATES.map(right_half);
        assert!(live != muted && muted != unknown && live != unknown);
    }

    #[test]
    fn an_overlay_has_round_transparent_corners() {
        for name in [None, Some("Voice of the game")] {
            let picture = overlay(name, State::Live, GREEN, 1.25).unwrap();
            let (x, y) = (picture.width() - 1, picture.height() - 1);
            assert_eq!([(0, 0), (x, 0), (0, y), (x, y)].map(|(x, y)| picture.pixel(x, y).unwrap().alpha()), [0; 4]);
            assert_eq!(picture.pixel(x / 2, 3).unwrap().alpha(), 255);
        }
    }
}
