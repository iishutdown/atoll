// Runs the island's components, the very same .js files as on Linux, in an embedded QuickJS.
// Each draw() records Cairo calls; Rust plays them back on a tiny-skia canvas.
use crate::canvas::Canvas;
use crate::font::{self, Weight};
use rquickjs::{CatchResultExt, Context, Function, Module, Runtime};
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;

const PRELUDE: &str = r#"
globalThis.__comps = {};
globalThis.__mem = {};
globalThis.__run = function (id, name, infoJson, color) {
    const comp = __comps[name];
    const info = JSON.parse(infoJson);
    info.memory = (__mem[id] ??= {});
    info.k = __lib.k;
    info.c = __lib.colors;
    info.color = color;
    const ops = [];
    let bold = false, size = 10;
    const cr = {
        moveTo: (x, y) => ops.push(['m', x, y]),
        lineTo: (x, y) => ops.push(['l', x, y]),
        curveTo: (a, b, c, d, e, f) => ops.push(['c', a, b, c, d, e, f]),
        arc: (x, y, r, a1, a2) => ops.push(['a', x, y, r, a1, a2]),
        arcNegative: (x, y, r, a1, a2) => ops.push(['an', x, y, r, a1, a2]),
        rectangle: (x, y, w, h) => ops.push(['r', x, y, w, h]),
        closePath: () => ops.push(['z']),
        newSubPath: () => ops.push(['ns']),
        newPath: () => ops.push(['np']),
        fill: () => ops.push(['f']),
        fillPreserve: () => ops.push(['fp']),
        stroke: () => ops.push(['s']),
        strokePreserve: () => ops.push(['sp']),
        clip: () => ops.push(['cl']),
        clipPreserve: () => ops.push(['clp']),
        resetClip: () => ops.push(['rc']),
        paint: () => ops.push(['P', 1]),
        paintWithAlpha: a => ops.push(['P', a]),
        setSourceRGBA: (r, g, b, a = 1) => ops.push(['rgba', r, g, b, a]),
        setSourceRGB: (r, g, b) => ops.push(['rgba', r, g, b, 1]),
        setLineWidth: w => ops.push(['lw', w]),
        setLineCap: c => ops.push(['lc', c]),
        setLineJoin: () => {},
        setOperator: () => {},
        save: () => ops.push(['save']),
        restore: () => ops.push(['restore']),
        translate: (x, y) => ops.push(['t', x, y]),
        scale: (x, y) => ops.push(['sc', x, y]),
        rotate: a => ops.push(['ro', a]),
        selectFontFace: (_family, _slant, weight) => { bold = weight === 1; ops.push(['ff', bold ? 1 : 0]); },
        setFontSize: s => { size = s; ops.push(['fs', s]); },
        textExtents: s => {
            const e = __measure(String(s), size, bold);
            return {xBearing: e[0], yBearing: e[1], width: e[2], height: e[3], xAdvance: e[4], yAdvance: 0};
        },
        showText: s => ops.push(['tx', String(s)]),
        $dispose: () => {},
    };
    comp.draw(cr, info);
    return JSON.stringify(ops);
};
"#;

#[derive(Deserialize, Clone, Debug, Default)]
pub struct Meta {
    pub about: Option<String>,
    pub kind: Option<String>,
    pub width: Option<f32>,
    pub card: Option<f32>,
    pub seconds: Option<f32>,
}

impl Meta {
    pub fn kind(&self) -> &str {
        self.kind.as_deref().unwrap_or("visual")
    }
}

pub struct Components {
    _rt: Runtime,
    ctx: Context,
    pub meta: BTreeMap<String, Meta>,
    pub errors: BTreeMap<String, String>,
    pub colors: BTreeMap<String, String>,
}

fn message(e: rquickjs::CaughtError) -> String {
    e.to_string()
}

impl Components {
    /// Loads lib.js and every components/*.js from the extension folder.
    pub fn load(ext: &Path) -> Result<Components, String> {
        let rt = Runtime::new().map_err(|e| e.to_string())?;
        rt.set_memory_limit(64 << 20);
        let ctx = Context::full(&rt).map_err(|e| e.to_string())?;
        let mut meta = BTreeMap::new();
        let mut errors = BTreeMap::new();
        let mut colors = BTreeMap::new();
        let lib = std::fs::read_to_string(ext.join("lib.js")).map_err(|e| format!("lib.js: {e}"))?;
        // lib.js imports GNOME's Gio and GLib only to find files; the drawing helpers need neither.
        let lib: String = lib.lines().map(|l| if l.trim_start().starts_with("import ") { "" } else { l }).collect::<Vec<_>>().join("\n");
        ctx.with(|ctx| -> Result<(), String> {
            let measure = Function::new(ctx.clone(), |s: String, size: f64, bold: bool| -> Vec<f64> {
                let (xb, yb, w, h, adv) = font::extents(&s, size as f32, if bold { Weight::Bold } else { Weight::Regular });
                vec![xb as f64, yb as f64, w as f64, h as f64, adv as f64]
            })
            .map_err(|e| e.to_string())?;
            ctx.globals().set("__measure", measure).map_err(|e| e.to_string())?;
            ctx.eval::<(), _>(PRELUDE).catch(&ctx).map_err(message)?;
            let (m, p) = Module::declare(ctx.clone(), "lib.js", lib).catch(&ctx).map_err(message)?.eval().catch(&ctx).map_err(message)?;
            p.finish::<()>().catch(&ctx).map_err(message)?;
            let ns = m.namespace().catch(&ctx).map_err(message)?;
            ctx.globals().set("__lib", ns).map_err(|e| e.to_string())?;
            let json: String = ctx.eval("JSON.stringify(__lib.colors)").catch(&ctx).map_err(message)?;
            colors = serde_json::from_str(&json).unwrap_or_default();

            let mut names: Vec<String> = std::fs::read_dir(ext.join("components"))
                .map_err(|e| format!("components: {e}"))?
                .flatten()
                .filter_map(|f| f.file_name().to_str().and_then(|n| n.strip_suffix(".js")).map(String::from))
                .collect();
            names.sort();
            for name in names {
                let src = match std::fs::read_to_string(ext.join("components").join(format!("{name}.js"))) {
                    Ok(s) => s,
                    Err(e) => {
                        errors.insert(name, e.to_string());
                        continue;
                    }
                };
                let r = (|| -> Result<Meta, String> {
                    let (m, p) = Module::declare(ctx.clone(), format!("components/{name}.js"), src)
                        .catch(&ctx).map_err(message)?.eval().catch(&ctx).map_err(message)?;
                    p.finish::<()>().catch(&ctx).map_err(message)?;
                    let ns = m.namespace().catch(&ctx).map_err(message)?;
                    let comps: rquickjs::Object = ctx.globals().get("__comps").map_err(|e| e.to_string())?;
                    comps.set(name.as_str(), ns).map_err(|e| e.to_string())?;
                    let json: String = ctx
                        .eval(format!(
                            "(() => {{ const m = __comps[{0}]; if (!m.meta?.about || typeof m.draw !== 'function') throw new Error('must export meta (with about) and draw'); return JSON.stringify(m.meta); }})()",
                            serde_json::to_string(&name).unwrap()
                        ))
                        .catch(&ctx)
                        .map_err(message)?;
                    serde_json::from_str(&json).map_err(|e| e.to_string())
                })();
                match r {
                    Ok(m) => {
                        meta.insert(name, m);
                    }
                    Err(e) => {
                        errors.insert(name, e);
                    }
                }
            }
            Ok(())
        })?;
        Ok(Components { _rt: rt, ctx, meta, errors, colors })
    }

    /// No components at all, when lib.js itself can't load: the island still shows its pill and text.
    pub fn empty() -> Components {
        let rt = Runtime::new().expect("QuickJS");
        let ctx = Context::full(&rt).expect("QuickJS");
        Components { _rt: rt, ctx, meta: BTreeMap::new(), errors: BTreeMap::new(), colors: BTreeMap::new() }
    }

    pub fn color(&self, name: &str) -> u32 {
        self.colors.get(name).and_then(|h| u32::from_str_radix(h.trim_start_matches('#'), 16).ok()).unwrap_or(0xd97757)
    }

    pub fn forget(&self, id: u64) {
        self.ctx.with(|ctx| {
            let _ = ctx.eval::<(), _>(format!("delete __mem[{id}]"));
        });
    }

    /// Runs one draw() and plays it back. An error switches the component off.
    pub fn draw(&mut self, name: &str, id: u64, info: &Value, color: &str, cv: &mut Canvas) -> Result<(), String> {
        if !self.meta.contains_key(name) {
            return Err(format!("no component {name}"));
        }
        let info = info.to_string();
        let ops = self.ctx.with(|ctx| -> Result<String, String> {
            let run: Function = ctx.globals().get("__run").map_err(|e| e.to_string())?;
            run.call::<_, String>((id, name, info, color)).catch(&ctx).map_err(message)
        });
        let ops = match ops {
            Ok(o) => o,
            Err(e) => {
                self.meta.remove(name);
                self.errors.insert(name.to_string(), e.clone());
                return Err(e);
            }
        };
        let ops: Vec<Vec<Value>> = serde_json::from_str(&ops).map_err(|e| e.to_string())?;
        play(&ops, cv);
        Ok(())
    }
}

fn play(ops: &[Vec<Value>], cv: &mut Canvas) {
    let f = |op: &Vec<Value>, i: usize| op.get(i).and_then(Value::as_f64).unwrap_or(f64::NAN) as f32;
    for op in ops {
        let Some(name) = op.first().and_then(Value::as_str) else { continue };
        let n = |i| f(op, i);
        match name {
            "m" => cv.move_to(n(1), n(2)),
            "l" => cv.line_to(n(1), n(2)),
            "c" => cv.curve_to(n(1), n(2), n(3), n(4), n(5), n(6)),
            "a" => cv.arc(n(1), n(2), n(3), n(4), n(5)),
            "an" => {
                // Drawn the other way round; enough for the shapes components make.
                let (a1, mut a2) = (n(4), n(5));
                while a2 > a1 {
                    a2 -= std::f32::consts::TAU;
                }
                cv.arc(n(1), n(2), n(3), a2, a1);
            }
            "r" => cv.rectangle(n(1), n(2), n(3), n(4)),
            "z" => cv.close_path(),
            "ns" => cv.new_sub_path(),
            "np" => cv.new_path(),
            "f" => cv.fill(),
            "fp" => cv.fill_preserve(),
            "s" => cv.stroke(),
            "sp" => cv.stroke_preserve(),
            "cl" => cv.clip(),
            "clp" => cv.clip_preserve(),
            "P" => cv.paint_all(n(1)),
            "rgba" => cv.set_rgba(n(1), n(2), n(3), n(4)),
            "lw" => cv.set_line_width(n(1)),
            "lc" => cv.set_line_cap(n(1) as i32),
            "save" => cv.save(),
            "restore" => cv.restore(),
            "t" => cv.translate(n(1), n(2)),
            "sc" => cv.scale(n(1), n(2)),
            "ro" => cv.rotate(n(1)),
            "ff" => cv.set_font(n(1) == 1.0),
            "fs" => cv.set_font_size(n(1)),
            "tx" => cv.show_text(op.get(1).and_then(Value::as_str).unwrap_or("")),
            _ => {}
        }
    }
}
