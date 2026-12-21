// Shared by the island and by scripts/preview.js: colours, drawing helpers and the component loader.
// No GNOME Shell imports here, so that components can be previewed outside the shell.
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

export const colors = {
    pill: '#262421', ivory: '#faf9f5', dim: '#b5b1a5', track: '#4a463f',
    clay: '#d97757', blush: '#f0a988', green: '#8fbf7f', red: '#e5695b', amber: '#eab64e', blue: '#7fa8d1',
};
export const stateColor = s => ({done: colors.green, failed: colors.red, action: colors.amber}[s] ?? colors.clay);

export const clamp = (x, lo = 0, hi = 1) => Math.max(lo, Math.min(hi, x));
export const mix = (a, b, x) => a + (b - a) * x;
export const smooth = x => (x = clamp(x), x * x * (3 - 2 * x));
export const outBack = x => (x = clamp(x), 1 + 2.7 * (x - 1) ** 3 + 1.7 * (x - 1) ** 2);
export const noise = i => { const s = Math.sin(i * 127.1 + 11.7) * 43758.5453; return s - Math.floor(s); };

// Helpers handed to every component as `k`. `cr` is a Cairo context.
export const k = {
    clamp, mix, smooth, outBack, noise,
    paint(cr, hex, alpha = 1) {
        const n = parseInt(hex.slice(1), 16);
        cr.setSourceRGBA((n >> 16 & 255) / 255, (n >> 8 & 255) / 255, (n & 255) / 255, clamp(alpha));
    },
    pill(cr, x, y, w, h, r = h / 2) {
        r = Math.max(0, Math.min(r, w / 2, h / 2));
        cr.newSubPath();
        cr.arc(x + w - r, y + r, r, -Math.PI / 2, 0);
        cr.arc(x + w - r, y + h - r, r, 0, Math.PI / 2);
        cr.arc(x + r, y + h - r, r, Math.PI / 2, Math.PI);
        cr.arc(x + r, y + r, r, Math.PI, 1.5 * Math.PI);
        cr.closePath();
    },
    dot(cr, x, y, r) {
        cr.newSubPath();
        cr.arc(x, y, Math.max(0, r), 0, 2 * Math.PI);
    },
    text(cr, s, x, y, size, {bold = false, align = 0} = {}) { // align: 0 left, 0.5 centre, 1 right; y is the middle
        cr.selectFontFace('Ubuntu Sans', 0, bold ? 1 : 0);
        cr.setFontSize(size);
        const e = cr.textExtents(s);
        cr.moveTo(x - (e.xBearing + e.width) * align, y + size * 0.35);
        cr.showText(s);
        cr.newPath();
    },
};

export async function loadComponents(dir, version) {
    const found = new Map(), errors = {};
    const names = [];
    const e = Gio.File.new_for_path(`${dir}/components`).enumerate_children('standard::name', 0, null);
    for (let i = e.next_file(null); i; i = e.next_file(null)) {
        if (i.get_name().endsWith('.js'))
            names.push(i.get_name().slice(0, -3));
    }
    for (const name of names.sort()) {
        try {
            const m = await import(`file://${dir}/components/${name}.js?v=${version}`);
            if (!m.meta?.about || typeof m.draw !== 'function')
                throw new Error('must export meta (with about) and draw');
            found.set(name, {name, kind: 'visual', width: 64, ...m.meta, draw: m.draw});
        } catch (err) {
            errors[name] = `${err}`;
        }
    }
    return {found, errors};
}
