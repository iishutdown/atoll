export const meta = {about: 'One segment per step; the current one breathes. The default with --steps 2/6 or a checklist.', width: 76, card: 10};

export function draw(cr, {w, h, t, task, color, c, k}) {
    const {done = 0, total = 1} = task.steps ?? {};
    const n = Math.min(total, 14), d = total > 14 ? done / total * 14 : done, gap = 3;
    const seg = (w - gap * (n - 1)) / n, H = Math.min(6, h);
    for (let i = 0; i < n; i++) {
        const now = i === Math.floor(d), grow = now ? 1 + Math.sin(t * 3.5) : 0;
        k.pill(cr, i * (seg + gap), (h - H - grow) / 2, seg, H + grow, 3);
        k.paint(cr, i < Math.floor(d) || now ? color : c.track, now ? 0.55 + 0.35 * Math.sin(t * 3.5) : 1);
        cr.fill();
    }
}
