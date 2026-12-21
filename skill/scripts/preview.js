// Draws a component without GNOME Shell: gjs -m preview.js NAME OUT.png ['{"data":{...},"percent":40}']
// Each row is the pill size, then the card size; each column is a later moment.
import Cairo from 'cairo';
import GLib from 'gi://GLib';
import System from 'system';
const [name, out, extra = '{}'] = ARGV;
const root = GLib.path_get_dirname(GLib.path_get_dirname(GLib.filename_from_uri(import.meta.url)[0]));
const ext = `${root}/extension/atoll@iishutdown.github.io`;
const {loadComponents, colors: c, k, stateColor} = await import(`file://${ext}/lib.js`);
const {found, errors} = await loadComponents(ext, '1');
const comp = found.get(name);
if (!comp) {
    printerr(errors[name] ?? `No component "${name}". There are: ${[...found.keys()].join(', ')}`);
    System.exit(1);
}
const Z = 3, N = 8, now = Date.now() / 1000;
const task = {id: 'preview', title: 'Preview', state: 'running', percent: 62, eta_seconds: 95, started: now - 120, updated: now,
    steps: {done: 2, total: 6}, ...JSON.parse(extra)};
const sizes = comp.kind === 'icon' ? [[20, 20]] : comp.kind === 'overlay' ? [[280, 28], [380, 120]]
    : [[comp.width, 26], ...comp.card ? [[348, comp.card]] : []];
const span = comp.seconds ?? 2.4, wide = Math.max(...sizes.map(s => s[0])), cols = wide > 120 ? 2 : N;
const surface = new Cairo.ImageSurface(Cairo.Format.ARGB32, (cols * (wide + 12) + 12) * Z,
    sizes.reduce((a, s) => a + (s[1] + 12) * Math.ceil(N / cols), 12) * Z);
const cr = new Cairo.Context(surface);
cr.scale(Z, Z);
k.paint(cr, c.pill);
cr.paint();
let y = 12;
for (const [w, h] of sizes) {
    const memory = {};
    for (let i = 0; i < N; i++) {
        const t = span * (i + 0.5) / N;
        cr.save();
        cr.translate(12 + (i % cols) * (wide + 12), y + Math.floor(i / cols) * (h + 12));
        cr.rectangle(0, 0, w, h);
        cr.clip();
        comp.draw(cr, {w, h, t, now: now + t, p: task.percent === null ? null : task.percent / 100, task, data: task.data ?? {},
            state: task.state, energy: 1, color: stateColor(task.state), memory, c, k});
        cr.restore();
    }
    y += (h + 12) * Math.ceil(N / cols);
}
surface.writeToPNG(out);
print(out);
