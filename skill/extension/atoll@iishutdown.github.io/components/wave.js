export const meta = {about: 'Bars moving like sound. For work with no known amount, and for audio.', width: 34, card: 26};

export function draw(cr, {w, h, t, color, k}) {
    const n = Math.max(5, Math.floor(w / 7)), step = w / n;
    for (let i = 0; i < n; i++) {
        const a = 0.5 + 0.5 * Math.sin(t * 4.2 + i * 0.85) * Math.sin(t * 1.7 - i * 0.5);
        const bh = k.mix(3, Math.min(h, 26) - 4, a);
        k.pill(cr, i * step + step / 2 - 1.75, (h - bh) / 2, 3.5, bh);
        k.paint(cr, color, 0.6 + 0.4 * a);
        cr.fill();
    }
}
