export const meta = {about: 'A soft light passing over the island. Plays by itself when a task starts.', kind: 'overlay', seconds: 0.9};

export function draw(cr, {w, h, t, c, k}) {
    const u = t / 0.9, x = k.mix(-40, w + 40, k.smooth(u));
    for (let i = -30; i <= 30; i++) {
        cr.rectangle(x + i, 0, 1, h);
        k.paint(cr, c.blush, 0.4 * (1 - Math.abs(i) / 31) * Math.sin(Math.PI * k.clamp(u)));
        cr.fill();
    }
}
