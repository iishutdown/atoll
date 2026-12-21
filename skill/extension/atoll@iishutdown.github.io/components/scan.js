export const meta = {about: 'A lens sweeping over lines. For searching, reading, checking and verifying.', width: 40, card: 26};

export function draw(cr, {w, h, t, color, c, k}) {
    const H = Math.min(h, 24), y0 = (h - H) / 2, x = k.mix(7, w - 7, 0.5 + 0.5 * Math.sin(t * 1.9));
    for (let i = 0; i < 3; i++) {
        const y = y0 + H * (0.25 + 0.25 * i), len = w * [0.9, 0.65, 0.8][i];
        k.pill(cr, 2, y - 1.25, len, 2.5);
        k.paint(cr, c.track);
        cr.fill();
        k.pill(cr, Math.max(2, x - 7), y - 1.25, Math.max(0, Math.min(2 + len, x + 7) - Math.max(2, x - 7)), 2.5);
        k.paint(cr, c.ivory);
        cr.fill();
    }
    k.dot(cr, x, h / 2, Math.min(7, H / 2 - 2));
    cr.setLineWidth(2);
    k.paint(cr, color);
    cr.stroke();
}
