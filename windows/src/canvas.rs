// A small Cairo look-alike on top of tiny-skia, so that the island's components, written for Cairo
// on Linux, draw the same way here. Points are transformed when they are added, as in Cairo.
use crate::font::{self, Seg, Weight};
use tiny_skia::{Color, FillRule, LineCap, Mask, Paint, PathBuilder, Pixmap, Stroke, Transform};

#[derive(Clone)]
struct State {
    ctm: Transform,
    color: Color,
    line_width: f32,
    cap: LineCap,
    clip: Option<Mask>,
    font_size: f32,
    weight: Weight,
}

pub struct Canvas<'a> {
    pub pix: &'a mut Pixmap,
    st: State,
    stack: Vec<State>,
    path: PathBuilder,
    current: Option<(f32, f32)>, // in user space
    start: Option<(f32, f32)>,
    empty: bool,
}

pub fn rgba(hex: u32, alpha: f32) -> Color {
    let mut c = Color::from_rgba8((hex >> 16 & 255) as u8, (hex >> 8 & 255) as u8, (hex & 255) as u8, 255);
    c.apply_opacity(alpha.clamp(0.0, 1.0));
    c
}

impl<'a> Canvas<'a> {
    pub fn new(pix: &'a mut Pixmap, base: Transform) -> Self {
        Canvas {
            pix,
            st: State { ctm: base, color: Color::BLACK, line_width: 2.0, cap: LineCap::Butt, clip: None, font_size: 10.0, weight: Weight::Regular },
            stack: Vec::new(),
            path: PathBuilder::new(),
            current: None,
            start: None,
            empty: true,
        }
    }

    fn dev(&self, x: f32, y: f32) -> (f32, f32) {
        let t = self.st.ctm;
        (t.sx * x + t.kx * y + t.tx, t.ky * x + t.sy * y + t.ty)
    }

    // ---- state ----
    pub fn save(&mut self) {
        self.stack.push(self.st.clone());
    }
    pub fn restore(&mut self) {
        if let Some(s) = self.stack.pop() {
            self.st = s;
        }
    }
    pub fn translate(&mut self, x: f32, y: f32) {
        self.st.ctm = self.st.ctm.pre_translate(x, y);
    }
    pub fn scale(&mut self, x: f32, y: f32) {
        self.st.ctm = self.st.ctm.pre_scale(x, y);
    }
    pub fn rotate(&mut self, a: f32) {
        let (s, c) = a.sin_cos();
        self.st.ctm = self.st.ctm.pre_concat(Transform::from_row(c, s, -s, c, 0.0, 0.0));
    }
    pub fn set_color(&mut self, c: Color) {
        self.st.color = c;
    }
    pub fn set_rgba(&mut self, r: f32, g: f32, b: f32, a: f32) {
        self.st.color = Color::from_rgba(r.clamp(0.0, 1.0), g.clamp(0.0, 1.0), b.clamp(0.0, 1.0), a.clamp(0.0, 1.0)).unwrap_or(Color::BLACK);
    }
    pub fn set_line_width(&mut self, w: f32) {
        self.st.line_width = w;
    }
    pub fn set_line_cap(&mut self, c: i32) {
        self.st.cap = match c {
            1 => LineCap::Round,
            2 => LineCap::Square,
            _ => LineCap::Butt,
        };
    }
    pub fn set_font(&mut self, bold: bool) {
        self.st.weight = if bold { Weight::Bold } else { Weight::Regular };
    }
    pub fn set_weight(&mut self, w: Weight) {
        self.st.weight = w;
    }
    pub fn set_font_size(&mut self, s: f32) {
        self.st.font_size = s;
    }
    pub fn transform(&self) -> Transform {
        self.st.ctm
    }

    // ---- path ----
    pub fn move_to(&mut self, x: f32, y: f32) {
        let (a, b) = self.dev(x, y);
        self.path.move_to(a, b);
        self.current = Some((x, y));
        self.start = Some((x, y));
        self.empty = false;
    }
    pub fn line_to(&mut self, x: f32, y: f32) {
        if self.current.is_none() {
            return self.move_to(x, y);
        }
        let (a, b) = self.dev(x, y);
        self.path.line_to(a, b);
        self.current = Some((x, y));
    }
    pub fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        if self.current.is_none() {
            self.move_to(x1, y1);
        }
        let (a, b) = self.dev(x1, y1);
        let (c, d) = self.dev(x2, y2);
        let (e, f) = self.dev(x, y);
        self.path.cubic_to(a, b, c, d, e, f);
        self.current = Some((x, y));
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let (a, b) = self.dev(x1, y1);
        let (c, d) = self.dev(x, y);
        self.path.quad_to(a, b, c, d);
        self.current = Some((x, y));
    }
    pub fn close_path(&mut self) {
        if self.current.is_some() {
            self.path.close();
            self.current = self.start;
        }
    }
    pub fn new_sub_path(&mut self) {
        self.current = None;
    }
    pub fn new_path(&mut self) {
        self.path = PathBuilder::new();
        self.current = None;
        self.start = None;
        self.empty = true;
    }
    pub fn rectangle(&mut self, x: f32, y: f32, w: f32, h: f32) {
        self.move_to(x, y);
        self.line_to(x + w, y);
        self.line_to(x + w, y + h);
        self.line_to(x, y + h);
        self.close_path();
    }
    /// Cairo's arc: counter-clockwise in maths terms, clockwise on screen, from a1 to a2 (a2 >= a1).
    pub fn arc(&mut self, xc: f32, yc: f32, r: f32, a1: f32, mut a2: f32) {
        let tau = std::f32::consts::TAU;
        if !(a1.is_finite() && a2.is_finite() && r.is_finite()) {
            return;
        }
        while a2 < a1 {
            a2 += tau;
        }
        if a2 - a1 > 4.0 * tau {
            a2 = a1 + tau + (a2 - a1) % tau;
        }
        let (sx, sy) = (xc + r * a1.cos(), yc + r * a1.sin());
        if self.current.is_some() {
            self.line_to(sx, sy);
        } else {
            self.move_to(sx, sy);
        }
        let n = ((a2 - a1) / (std::f32::consts::FRAC_PI_2)).ceil().max(1.0) as usize;
        let step = (a2 - a1) / n as f32;
        let k = 4.0 / 3.0 * (step / 4.0).tan();
        let mut a = a1;
        for _ in 0..n {
            let b = a + step;
            let (ca, sa, cb, sb) = (a.cos(), a.sin(), b.cos(), b.sin());
            self.curve_to(
                xc + r * (ca - k * sa), yc + r * (sa + k * ca),
                xc + r * (cb + k * sb), yc + r * (sb - k * cb),
                xc + r * cb, yc + r * sb,
            );
            a = b;
        }
    }

    fn take(&mut self, keep: bool) -> Option<tiny_skia::Path> {
        if self.empty {
            return None;
        }
        let pb = if keep { self.path.clone() } else { std::mem::replace(&mut self.path, PathBuilder::new()) };
        if !keep {
            self.current = None;
            self.start = None;
            self.empty = true;
        }
        pb.finish()
    }

    fn paint(&self) -> Paint<'static> {
        let mut p = Paint::default();
        p.set_color(self.st.color);
        p.anti_alias = true;
        p
    }

    pub fn fill(&mut self) {
        self.fill_impl(false)
    }
    pub fn fill_preserve(&mut self) {
        self.fill_impl(true)
    }
    fn fill_impl(&mut self, keep: bool) {
        if let Some(path) = self.take(keep) {
            let paint = self.paint();
            self.pix.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), self.st.clip.as_ref());
        }
    }
    pub fn stroke(&mut self) {
        self.stroke_impl(false)
    }
    pub fn stroke_preserve(&mut self) {
        self.stroke_impl(true)
    }
    fn stroke_impl(&mut self, keep: bool) {
        if let Some(path) = self.take(keep) {
            let t = self.st.ctm;
            let scale = (t.sx * t.sy - t.kx * t.ky).abs().sqrt();
            let stroke = Stroke { width: (self.st.line_width * scale).max(0.01), line_cap: self.st.cap, ..Stroke::default() };
            let paint = self.paint();
            self.pix.stroke_path(&path, &paint, &stroke, Transform::identity(), self.st.clip.as_ref());
        }
    }
    pub fn clip(&mut self) {
        self.clip_impl(false)
    }
    pub fn clip_preserve(&mut self) {
        self.clip_impl(true)
    }
    fn clip_impl(&mut self, keep: bool) {
        let Some(path) = self.take(keep) else { return };
        match &mut self.st.clip {
            Some(m) => m.intersect_path(&path, FillRule::Winding, true, Transform::identity()),
            None => {
                if let Some(mut m) = Mask::new(self.pix.width(), self.pix.height()) {
                    m.fill_path(&path, FillRule::Winding, true, Transform::identity());
                    self.st.clip = Some(m);
                }
            }
        }
    }
    pub fn paint_all(&mut self, alpha: f32) {
        let mut c = self.st.color;
        c.apply_opacity(alpha);
        let saved = self.st.color;
        self.st.color = c;
        self.save();
        self.st.ctm = Transform::identity();
        self.new_path();
        self.rectangle(0.0, 0.0, self.pix.width() as f32, self.pix.height() as f32);
        self.fill();
        self.restore();
        self.st.color = saved;
    }

    // ---- text ----
    pub fn text_extents(&self, s: &str) -> (f32, f32, f32, f32, f32) {
        font::extents(s, self.st.font_size, self.st.weight)
    }
    /// Fills `s` at the current point, which is the start of its baseline, and moves the point past it.
    pub fn show_text(&mut self, s: &str) {
        let (x, y) = self.current.unwrap_or((0.0, 0.0));
        let (size, w) = (self.st.font_size, self.st.weight);
        let saved = std::mem::replace(&mut self.path, PathBuilder::new());
        let (sc, ss, se) = (self.current, self.start, self.empty);
        self.current = None;
        self.empty = true;
        let mut segs = Vec::new();
        font::outline(s, x, y, size, w, &mut |seg| segs.push(seg));
        for seg in segs {
            match seg {
                Seg::Move(a, b) => self.move_to(a, b),
                Seg::Line(a, b) => self.line_to(a, b),
                Seg::Quad(a, b, c, d) => self.quad_to(a, b, c, d),
                Seg::Cubic(a, b, c, d, e, f) => self.curve_to(a, b, c, d, e, f),
                Seg::Close => self.close_path(),
            }
        }
        self.fill();
        self.path = saved;
        self.start = ss;
        self.empty = se;
        let adv = font::width(s, size, w);
        self.current = sc.map(|(x, y)| (x + adv, y)).or(Some((x + adv, y)));
    }

    // ---- helpers used by the island itself ----
    pub fn pill(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32) {
        let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
        let pi = std::f32::consts::PI;
        self.new_sub_path();
        self.arc(x + w - r, y + r, r, -pi / 2.0, 0.0);
        self.arc(x + w - r, y + h - r, r, 0.0, pi / 2.0);
        self.arc(x + r, y + h - r, r, pi / 2.0, pi);
        self.arc(x + r, y + r, r, pi, 1.5 * pi);
        self.close_path();
    }
    /// Text with its top-left corner at (x, y).
    pub fn label(&mut self, s: &str, x: f32, y: f32, size: f32, w: Weight, color: Color) {
        let (_, base) = font::line_metrics(size, w);
        self.set_color(color);
        self.set_font_size(size);
        self.set_weight(w);
        self.new_path();
        self.move_to(x, y + base);
        self.show_text(s);
        self.new_path();
    }
}
