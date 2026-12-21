// The system's UI font, read once, measured and turned into outlines for the canvas.
use std::sync::OnceLock;
use ttf_parser::{Face, GlyphId, OutlineBuilder};

pub struct Fonts {
    regular: Face<'static>,
    semibold: Face<'static>,
    bold: Face<'static>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Weight {
    Regular,
    Semibold,
    Bold,
}

fn candidates(w: Weight) -> Vec<String> {
    let mut out = Vec::new();
    if let Ok(dir) = std::env::var("ATOLL_FONT_DIR") {
        for f in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let name = f.file_name().to_string_lossy().to_lowercase();
            let fits = match w {
                Weight::Regular => name.contains("regular"),
                Weight::Semibold => name.contains("semibold"),
                Weight::Bold => name.contains("bold") && !name.contains("semi") && !name.contains("extra"),
            };
            if fits && !name.contains("italic") {
                out.push(f.path().to_string_lossy().into_owned());
            }
        }
    }
    let win = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    let names: &[&str] = match w {
        Weight::Regular => &["segoeui.ttf", "arial.ttf", "tahoma.ttf"],
        Weight::Semibold => &["seguisb.ttf", "segoeuib.ttf", "arialbd.ttf", "tahomabd.ttf", "tahoma.ttf"],
        Weight::Bold => &["segoeuib.ttf", "arialbd.ttf", "tahomabd.ttf", "tahoma.ttf"],
    };
    for n in names {
        out.push(format!("{win}\\Fonts\\{n}"));
    }
    let linux: &[&str] = match w {
        Weight::Regular => &["/usr/share/fonts/opentype/inter/Inter-Regular.otf", "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"],
        Weight::Semibold => &["/usr/share/fonts/opentype/inter/Inter-SemiBold.otf", "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf"],
        Weight::Bold => &["/usr/share/fonts/opentype/inter/Inter-Bold.otf", "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf"],
    };
    out.extend(linux.iter().map(|s| s.to_string()));
    out
}

fn load(w: Weight) -> Face<'static> {
    for path in candidates(w) {
        if let Ok(bytes) = std::fs::read(&path) {
            let bytes: &'static [u8] = Box::leak(bytes.into_boxed_slice());
            if let Ok(face) = Face::parse(bytes, 0) {
                return face;
            }
        }
    }
    // Any font at all, rather than no text.
    let win = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    for dir in [format!("{win}\\Fonts"), "/usr/share/fonts/truetype/dejavu".into()] {
        for f in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            if let Ok(bytes) = std::fs::read(f.path()) {
                let bytes: &'static [u8] = Box::leak(bytes.into_boxed_slice());
                if let Ok(face) = Face::parse(bytes, 0) {
                    return face;
                }
            }
        }
    }
    panic!("Atoll found no font to draw text with");
}

pub fn fonts() -> &'static Fonts {
    static F: OnceLock<Fonts> = OnceLock::new();
    F.get_or_init(|| Fonts { regular: load(Weight::Regular), semibold: load(Weight::Semibold), bold: load(Weight::Bold) })
}

impl Fonts {
    pub fn face(&self, w: Weight) -> &Face<'static> {
        match w {
            Weight::Regular => &self.regular,
            Weight::Semibold => &self.semibold,
            Weight::Bold => &self.bold,
        }
    }
}

fn glyph(face: &Face, c: char) -> GlyphId {
    face.glyph_index(c).or_else(|| face.glyph_index('?')).unwrap_or(GlyphId(0))
}

/// Width of a line of text in pixels at `size`.
pub fn width(text: &str, size: f32, w: Weight) -> f32 {
    let face = fonts().face(w);
    let s = size / face.units_per_em() as f32;
    text.chars().map(|c| face.glyph_hor_advance(glyph(face, c)).unwrap_or(0) as f32 * s).sum()
}

/// Cairo-style extents: (x_bearing, y_bearing, width, height, x_advance).
pub fn extents(text: &str, size: f32, w: Weight) -> (f32, f32, f32, f32, f32) {
    let face = fonts().face(w);
    let s = size / face.units_per_em() as f32;
    let (mut x, mut lo, mut hi, mut top, mut bottom) = (0f32, f32::MAX, f32::MIN, f32::MAX, f32::MIN);
    for c in text.chars() {
        let g = glyph(face, c);
        if let Some(b) = face.glyph_bounding_box(g) {
            lo = lo.min(x + b.x_min as f32 * s);
            hi = hi.max(x + b.x_max as f32 * s);
            top = top.min(-b.y_max as f32 * s);
            bottom = bottom.max(-b.y_min as f32 * s);
        }
        x += face.glyph_hor_advance(g).unwrap_or(0) as f32 * s;
    }
    if lo > hi {
        return (0.0, 0.0, 0.0, 0.0, x);
    }
    (lo, top, hi - lo, bottom - top, x)
}

/// Line height and the distance from the top of a line to its baseline.
pub fn line_metrics(size: f32, w: Weight) -> (f32, f32) {
    let face = fonts().face(w);
    let s = size / face.units_per_em() as f32;
    let asc = face.ascender() as f32 * s;
    let desc = -face.descender() as f32 * s;
    let gap = face.line_gap() as f32 * s;
    (asc + desc + gap, asc + gap / 2.0)
}

/// Sends the outlines of `text`, with its baseline starting at (x, y), to `sink` in user space.
pub fn outline(text: &str, x: f32, y: f32, size: f32, w: Weight, sink: &mut dyn FnMut(Seg)) {
    let face = fonts().face(w);
    let s = size / face.units_per_em() as f32;
    let mut pen = x;
    for c in text.chars() {
        let g = glyph(face, c);
        let mut b = Builder { x: pen, y, s, sink: &mut *sink };
        face.outline_glyph(g, &mut b);
        pen += face.glyph_hor_advance(g).unwrap_or(0) as f32 * s;
    }
}

pub enum Seg {
    Move(f32, f32),
    Line(f32, f32),
    Quad(f32, f32, f32, f32),
    Cubic(f32, f32, f32, f32, f32, f32),
    Close,
}

struct Builder<'a> {
    x: f32,
    y: f32,
    s: f32,
    sink: &'a mut dyn FnMut(Seg),
}

impl Builder<'_> {
    fn p(&self, x: f32, y: f32) -> (f32, f32) {
        (self.x + x * self.s, self.y - y * self.s)
    }
}

impl OutlineBuilder for Builder<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        let (a, b) = self.p(x, y);
        (self.sink)(Seg::Move(a, b));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        let (a, b) = self.p(x, y);
        (self.sink)(Seg::Line(a, b));
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let (a, b) = self.p(x1, y1);
        let (c, d) = self.p(x, y);
        (self.sink)(Seg::Quad(a, b, c, d));
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let (a, b) = self.p(x1, y1);
        let (c, d) = self.p(x2, y2);
        let (e, f) = self.p(x, y);
        (self.sink)(Seg::Cubic(a, b, c, d, e, f));
    }
    fn close(&mut self) {
        (self.sink)(Seg::Close);
    }
}

/// Shortens `text` with an ellipsis so that it fits in `max` pixels.
pub fn ellipsize(text: &str, size: f32, w: Weight, max: f32) -> String {
    if width(text, size, w) <= max {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut n = chars.len();
    while n > 0 {
        let s: String = chars[..n].iter().collect::<String>().trim_end().to_string() + "…";
        if width(&s, size, w) <= max {
            return s;
        }
        n -= 1;
    }
    "…".into()
}

/// Breaks `text` into lines no wider than `max`, at spaces where it can, inside words where it must.
pub fn wrap(text: &str, size: f32, w: Weight, max: f32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in text.split(' ') {
        let candidate = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
        if width(&candidate, size, w) <= max {
            line = candidate;
            continue;
        }
        if !line.is_empty() {
            lines.push(std::mem::take(&mut line));
        }
        let mut piece = String::new();
        for c in word.chars() {
            piece.push(c);
            if width(&piece, size, w) > max && piece.chars().count() > 1 {
                piece.pop();
                lines.push(std::mem::take(&mut piece));
                piece.push(c);
            }
        }
        line = piece;
    }
    if !line.is_empty() || lines.is_empty() {
        lines.push(line);
    }
    lines
}
