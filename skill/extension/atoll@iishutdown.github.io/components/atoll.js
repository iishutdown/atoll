export const meta = {about: 'The Atoll logo: a ring of land around a lagoon. Turns and ripples while working.', kind: 'icon'};

export function draw(cr, {w, h, t, state, energy, color, c, k}) {
    const R = Math.min(w, h) / 2 - 2.2, turn = energy * (state === 'running' ? t * 0.9 : Math.sin(t * 4) * 0.3);
    cr.translate(w / 2, h / 2);
    for (let i = 0; i < 2; i++) { // ripples in the lagoon
        const u = (t * 0.6 + i / 2) % 1;
        k.dot(cr, 0, 0, 1.5 + (R - 3) * u);
        cr.setLineWidth(1);
        k.paint(cr, c.blue, energy * 0.8 * (1 - u));
        cr.stroke();
    }
    k.dot(cr, 0, 0, 2.2 + 0.5 * energy * Math.sin(t * 4));
    k.paint(cr, c.blue);
    cr.fill();
    cr.rotate(turn - 0.5);
    cr.setLineCap(1);
    k.paint(cr, color);
    for (const [from, to, width] of [[0, 2.5, 3.6], [3.15, 4.35, 2.8], [4.95, 5.6, 3.2]]) { // three islets
        cr.setLineWidth(width);
        cr.newSubPath();
        cr.arc(0, 0, R, from, to);
        cr.stroke();
    }
}
