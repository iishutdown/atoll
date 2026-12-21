export const meta = {about: 'A small ring that closes as the task advances. Good when space is short.', width: 20};

export function draw(cr, {w, h, t, p, color, c, k}) {
    const r = Math.min(w, h) / 2 - 2, from = -Math.PI / 2 + (p === null ? t * 4 : 0);
    const part = p === null ? 0.3 + 0.2 * Math.sin(t * 2.5) : Math.max(0.02, p);
    cr.setLineWidth(3);
    cr.setLineCap(1);
    k.dot(cr, w / 2, h / 2, r);
    k.paint(cr, c.track);
    cr.stroke();
    cr.arc(w / 2, h / 2, r, from, from + 2 * Math.PI * part);
    k.paint(cr, color);
    cr.stroke();
}
