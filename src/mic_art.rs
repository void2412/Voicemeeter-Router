//! The pictures of the mic trays. The symbols, their colours and the overlay are those of MicTray 1.2.0.

use crate::mics::{self, Look, Mic, State};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use tiny_skia::{
    Color, FillRule, IntSize, LineCap, LineJoin, Paint, PathBuilder, Pixmap, PixmapPaint, Stroke, Transform,
};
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

/// Of the symbol that it has in this state. With a picture it is the first one, in case the picture is missing.
pub fn colour_of(mic: &Mic, state: State) -> Rgb {
    if state == State::Unknown {
        return GREY;
    }
    let muted = state == State::Muted;
    colour(mic.look(muted)).or_else(|| colour(Mic::default().look(muted))).unwrap_or(GREY)
}

/// A picture of the user's, as large as `SIDE`. It is equal only to itself.
#[derive(Clone)]
pub struct Chosen(Arc<Pixmap>);

impl PartialEq for Chosen {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for Chosen {}

impl std::fmt::Debug for Chosen {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "Chosen({:p})", self.0)
    }
}

const SIDE: u32 = 64;
const LARGEST_SIDE: u32 = 8192;
const LARGEST_FILE: u64 = 50_000_000;

/// The pictures that the mic trays have now.
#[derive(Default)]
pub struct Pictures(BTreeMap<String, Chosen>);

impl Pictures {
    /// Reads what is new. One that is missing is looked for again each time.
    // shortcut: on the thread of the window, because copies are small; in the background if users put large files there by hand.
    pub fn update(&mut self, mics: &BTreeMap<u16, Mic>, folder: &Path) {
        let mut before = std::mem::take(&mut self.0);
        for look in mics.values().flat_map(|mic| [&mic.live, &mic.muted]) {
            let Look::Picture(file) = look else { continue };
            if self.0.contains_key(file) {
                continue;
            }
            let read = || read_picture(&folder.join(file)).map(|picture| Chosen(Arc::new(picture)));
            match before.remove(file).map_or_else(read, Ok) {
                Ok(picture) => _ = self.0.insert(file.clone(), picture),
                Err(e) => log::warn!("{file}: the first colour is used: {e}"),
            }
        }
    }

    /// `None` if it has none in this state, or if that is missing.
    pub fn of(&self, mic: &Mic, state: State) -> Option<Chosen> {
        match mic.look(state == State::Muted) {
            Look::Picture(file) if state != State::Unknown => self.0.get(file).cloned(),
            _ => None,
        }
    }
}

pub fn read_picture(path: &Path) -> std::result::Result<Pixmap, String> {
    parse_picture(mics::read(path, LARGEST_FILE, "it is larger than 50 MB")?)
}

/// In the middle of a transparent square, as large as possible.
fn parse_picture(bytes: Vec<u8>) -> std::result::Result<Pixmap, String> {
    use image::{DynamicImage, ImageDecoder as _, ImageFormat::*, RgbaImage, imageops};
    let reader = image::ImageReader::new(std::io::Cursor::new(bytes));
    let mut reader = reader.with_guessed_format().map_err(|e| e.to_string())?;
    if !matches!(reader.format(), Some(Png | Ico | Jpeg | Bmp)) {
        return Err("it is not a PNG, ICO, JPEG or BMP file".into());
    }
    let mut limits = image::Limits::default();
    // Enough for the largest one with 16 bits for each part, and its halves.
    limits.max_alloc = Some(1 << 30);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().map_err(|e| format!("it is damaged: {e}"))?;
    let (width, height) = decoder.dimensions();
    if width.max(height) > LARGEST_SIDE {
        return Err(format!("it is larger than {LARGEST_SIDE} by {LARGEST_SIDE} pixels"));
    }
    // Photos say how the camera was held.
    let turned = decoder.orientation().map_err(|e| format!("it is damaged: {e}"))?;
    let mut picture = DynamicImage::from_decoder(decoder).map_err(|e| format!("it is damaged: {e}"))?;
    picture.apply_orientation(turned);
    let mut picture = picture.into_rgba8();
    // What is transparent must not colour its edge.
    for pixel in picture.pixels_mut() {
        let [r, g, b, a] = pixel.0;
        let pixel_now = tiny_skia::ColorU8::from_rgba(r, g, b, a).premultiply();
        pixel.0 = [pixel_now.red(), pixel_now.green(), pixel_now.blue(), a];
    }
    let (width, height) = picture.dimensions();
    let scale = SIDE as f32 / width.max(height) as f32;
    let [width, height] = [width, height].map(|side| ((side as f32 * scale).round() as u32).clamp(1, SIDE));
    let small = imageops::resize(&picture, width, height, imageops::FilterType::Triangle);
    let mut square = RgbaImage::new(SIDE, SIDE);
    imageops::replace(&mut square, &small, ((SIDE - width) / 2) as i64, ((SIDE - height) / 2) as i64);
    pixmap(square).ok_or_else(|| "it is damaged".into())
}

fn pixmap(premultiplied: image::RgbaImage) -> Option<Pixmap> {
    let size = IntSize::from_wh(premultiplied.width(), premultiplied.height())?;
    Pixmap::from_vec(premultiplied.into_raw(), size)
}

/// Copies a picture that the user has chosen into the folder mic-trays, as small as it is needed. Returns its name there.
pub fn copy(from: &Path, folder: &Path) -> std::result::Result<String, String> {
    let png = read_picture(from)?.encode_png().map_err(|e| e.to_string())?;
    mics::keep(folder, "picture", "png", &png)
}

/// What the user sees for a state: the picture, or the symbol if there is none.
pub fn mark(state: State, colour: Rgb, picture: Option<&Chosen>, side: u32) -> Pixmap {
    let small = picture.and_then(|Chosen(picture)| {
        let picture = image::RgbaImage::from_raw(SIDE, SIDE, picture.data().to_vec())?;
        pixmap(image::imageops::resize(&picture, side, side, image::imageops::FilterType::Triangle))
    });
    small.unwrap_or_else(|| symbol(state, colour, side))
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

/// `mark`: the symbol or picture, from its side in pixels.
pub fn overlay(name: Option<&str>, state: State, mark: impl Fn(u32) -> Pixmap, scale: f32) -> Result<Pixmap> {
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
    let mark = mark(side);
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
    use crate::mics::tests::Folder;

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
                let picture = overlay(None, state, |side| symbol(state, GREEN, side), scale).unwrap();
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
                    let picture = overlay(Some(name), state, |side| symbol(state, GREEN, side), scale).unwrap();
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
            let picture = overlay(Some(long), state, |side| symbol(state, GREEN, side), 1.).unwrap();
            let pixel = |i: u32| picture.pixel(160 + i % 95, i / 95).unwrap();
            (0..95 * 44).map(|i| pixel(i).green() > 128).collect::<Vec<_>>()
        };
        let [live, muted, unknown] = STATES.map(right_half);
        assert!(live != muted && muted != unknown && live != unknown);
    }

    #[test]
    fn an_overlay_has_round_transparent_corners() {
        for name in [None, Some("Voice of the game")] {
            let picture = overlay(name, State::Live, |side| symbol(State::Live, GREEN, side), 1.25).unwrap();
            let (x, y) = (picture.width() - 1, picture.height() - 1);
            assert_eq!([(0, 0), (x, 0), (0, y), (x, y)].map(|(x, y)| picture.pixel(x, y).unwrap().alpha()), [0; 4]);
            assert_eq!(picture.pixel(x / 2, 3).unwrap().alpha(), 255);
        }
    }

    const RED: [u8; 4] = [255, 0, 0, 255];

    /// The file of a picture with this size, with the colour of each place.
    fn file(format: image::ImageFormat, width: u32, height: u32, colour: impl Fn(u32, u32) -> [u8; 4]) -> Vec<u8> {
        let picture = image::RgbaImage::from_fn(width, height, |x, y| image::Rgba(colour(x, y)));
        let picture = image::DynamicImage::from(picture);
        // JPEG has no transparency.
        let jpeg = format == image::ImageFormat::Jpeg;
        let picture = if jpeg { picture.into_rgb8().into() } else { picture };
        let mut file = std::io::Cursor::new(Vec::new());
        picture.write_to(&mut file, format).unwrap();
        file.into_inner()
    }

    fn rgba(picture: &Pixmap, x: u32, y: u32) -> [u8; 4] {
        let pixel = picture.pixel(x, y).unwrap();
        [pixel.red(), pixel.green(), pixel.blue(), pixel.alpha()]
    }

    #[test]
    fn a_picture_keeps_its_proportions_and_its_transparency() {
        use image::ImageFormat::*;
        for format in [Png, Ico, Jpeg, Bmp] {
            for (width, height) in [(200, 100), (100, 200), (20, 10), (64, 64), (256, 1), (1, 256)] {
                let picture = parse_picture(file(format, width, height, |_, _| RED)).unwrap();
                assert_eq!((picture.width(), picture.height()), (64, 64));
                let filled = (0..64 * 64).filter(|i| rgba(&picture, i % 64, i / 64)[3] == 255).count() as u32;
                let [wide, high] = [width, height].map(|side| (side * 64 / width.max(height)).max(1));
                assert_eq!(filled, wide * high, "{format:?}, {width} by {height}");
                let [r, g, b, a] = rgba(&picture, 32 - (wide == 1) as u32, 32 - (high == 1) as u32);
                assert!(r > 250 && g < 5 && b < 5 && a == 255, "{format:?}: {r} {g} {b} {a}");
            }
        }
        // Transparent green on the left: nothing of it is seen, not even at the edge.
        for format in [Png, Ico] {
            let half = |x, _| if x < 50 { [0, 255, 0, 0] } else { RED };
            let picture = parse_picture(file(format, 100, 100, half)).unwrap();
            assert_eq!((rgba(&picture, 10, 32), rgba(&picture, 54, 32)), ([0; 4], RED));
            assert!((0..64).all(|x| rgba(&picture, x, 32)[1] == 0), "{format:?}");
            let small = mark(State::Live, GREEN, Some(&Chosen(Arc::new(picture))), 16);
            assert_eq!((small.width(), rgba(&small, 2, 8), rgba(&small, 13, 8)), (16, [0; 4], RED));
        }
    }

    #[test]
    fn a_photo_is_shown_as_the_camera_was_held() {
        // Orientation 6: what is on the left in the file belongs at the top.
        let blue = [0, 0, 255, 255];
        let mut photo = file(image::ImageFormat::Jpeg, 64, 64, |x, _| if x < 32 { RED } else { blue });
        let exif = b"\xff\xe1\0\x22Exif\0\0II\x2a\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0";
        photo.splice(2..2, *exif);
        let picture = parse_picture(photo).unwrap();
        let [top, bottom] = [8, 56].map(|y| [8, 56].map(|x| rgba(&picture, x, y)));
        assert!(
            top.iter().all(|pixel| pixel[0] > 200) && bottom.iter().all(|pixel| pixel[2] > 200),
            "{top:?} {bottom:?}"
        );
    }

    #[test]
    fn what_is_no_usable_picture_is_refused() {
        use image::ImageFormat::*;
        for bytes in [b"".as_slice(), b"no picture", b"GIF89a\x01\0\x01\0\0\0\0;", b"<svg/>"] {
            assert_eq!(parse_picture(bytes.into()).unwrap_err(), "it is not a PNG, ICO, JPEG or BMP file");
        }
        for format in [Png, Ico, Jpeg, Bmp] {
            let whole = file(format, 100, 100, |x, y| [x as u8, y as u8, 0, 255]);
            for length in [whole.len() / 40, whole.len() / 2] {
                // Of a JPEG, as browsers do, what is there may be shown.
                match parse_picture(whole[..length.max(10)].into()) {
                    Err(reason) => assert!(reason.starts_with("it is damaged"), "{format:?}: {reason}"),
                    Ok(_) => assert_eq!((format, length), (Jpeg, whole.len() / 2)),
                }
            }
        }
        for (width, height) in [(8193, 1), (1, 8193)] {
            let reason = parse_picture(file(Png, width, height, |_, _| RED)).unwrap_err();
            assert_eq!(reason, "it is larger than 8192 by 8192 pixels");
        }
        assert!(parse_picture(file(Png, 8192, 1, |_, _| RED)).is_ok());
        // One that says it is huge is refused before there is memory for it.
        let mut huge = file(Bmp, 1, 1, |_, _| RED);
        huge[18..26].copy_from_slice(&[0x60, 0xea, 0, 0, 0x60, 0xea, 0, 0]);
        assert_eq!(parse_picture(huge).unwrap_err(), "it is larger than 8192 by 8192 pixels");

        let folder = Folder::new("large-picture");
        let large = folder.beside("large.png");
        std::fs::File::create(&large).unwrap().set_len(LARGEST_FILE + 1).unwrap();
        assert_eq!(copy(&large, &folder.mic_trays()).unwrap_err(), "it is larger than 50 MB");
        assert!(copy(&folder.beside("missing.png"), &folder.mic_trays()).is_err());
        assert!(folder.files().is_empty(), "nothing is copied");
    }

    #[test]
    fn a_missing_picture_gives_the_first_colour() {
        let folder = Folder::new("pictures");
        let from = folder.beside("photo.bmp");
        std::fs::write(&from, file(image::ImageFormat::Bmp, 300, 200, |_, _| RED)).unwrap();
        assert_eq!(copy(&from, &folder.mic_trays()), Ok("picture-1.png".into()));
        std::fs::remove_file(&from).unwrap();
        let [there, gone] = ["picture-1.png", "picture-2.png"].map(|name| Look::Picture(name.into()));
        let mic = Mic { live: gone.clone(), muted: there.clone(), ..Default::default() };
        let mics = BTreeMap::from([(1, mic.clone()), (2, Mic { live: there, muted: gone, ..Default::default() })]);
        let mut pictures = Pictures::default();
        pictures.update(&mics, &folder.mic_trays());
        assert_eq!((pictures.of(&mic, State::Live), pictures.of(&mic, State::Unknown)), (None, None));
        assert_eq!(
            STATES.map(|state| colour_of(&mic, state)),
            [&Look::Green, &Look::Yellow]
                .map(|look| colour(look).unwrap())
                .into_iter()
                .chain([GREY])
                .collect::<Vec<_>>()[..]
        );
        let muted = pictures.of(&mic, State::Muted).unwrap();
        assert_eq!(pictures.of(&mics[&2], State::Live), Some(muted.clone()), "one file, one picture");
        assert_eq!(rgba(&mark(State::Muted, GREY, Some(&muted), 32), 16, 16), RED);
        let symbols = mark(State::Live, GREEN, None, 32) == symbol(State::Live, GREEN, 32);
        assert!(symbols);
        // What was read stays, also if the user has now deleted the file. What has come back is found.
        std::fs::rename(folder.mic_trays().join("picture-1.png"), folder.mic_trays().join("picture-2.png")).unwrap();
        pictures.update(&mics, &folder.mic_trays());
        assert_eq!(pictures.of(&mic, State::Muted), Some(muted));
        assert!(pictures.of(&mic, State::Live).is_some());
    }
}
