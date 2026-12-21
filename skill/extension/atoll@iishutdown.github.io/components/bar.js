export const meta = {about: 'A filling bar with a light running along it. The default when a percentage is known.', width: 80, card: 10};

export function draw(cr, {w, h, t, p, state, color, c, k}) {
    const H = Math.min(8, h), y = (h - H) / 2;
    k.pill(cr, 0, y, w, H);
    k.paint(cr, c.track);
    cr.fillPreserve();
    cr.clip();
    let x = 0, len = w * (p ?? 0);
    if (p === null) { // unknown amount: a blob that stretches as it crosses
        const u = (t * 0.6) % 1;
        x = k.mix(-0.4, 1, k.smooth(u)) * w;
        len = w * (0.25 + 0.3 * Math.sin(Math.PI * u));
    } else {
        len = Math.max(H, len);
    }
    k.pill(cr, x, y, len, H);
    k.paint(cr, color);
    cr.fillPreserve();
    cr.clip();
    if (state === 'running' && p !== null) {
        const s = k.mix(-20, w + 60, (t * 0.45) % 1);
        for (let i = -12; i <= 12; i++) {
            cr.rectangle(s + i, y, 1, H);
            k.paint(cr, c.ivory, 0.45 * (1 - Math.abs(i) / 13));
            cr.fill();
        }
    }
}
