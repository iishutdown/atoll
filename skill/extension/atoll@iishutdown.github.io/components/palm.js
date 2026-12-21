export const meta = {about: 'A palm tree on its islet. Sways in the wind while working.', kind: 'icon'};

export function draw(cr, {w, h, t, energy, color, c, k}) {
    const s = Math.min(w, h) / 20, sway = energy * Math.sin(t * 2.6);
    cr.translate(w / 2 - 10 * s, h / 2 - 10 * s);
    cr.scale(s, s);
    cr.setLineCap(1);
    cr.moveTo(3, 18);
    cr.curveTo(6, 14.8, 14, 14.8, 17, 18);
    cr.closePath();
    k.paint(cr, c.amber);
    cr.fill();
    const x = 10.3 + sway, y = 6.5;
    cr.moveTo(9, 16);
    cr.curveTo(9, 12, 10 + sway * 0.4, 9, x, y);
    cr.setLineWidth(1.8);
    k.paint(cr, color);
    cr.stroke();
    cr.setLineWidth(2);
    k.paint(cr, c.green);
    for (const [dx, dy, up] of [[-7.5, 2.5, -3], [-5, -3.5, -3.5], [5, -3, -3], [6.8, 3, -2.5], [-3, 5, -0.5]]) {
        cr.moveTo(x, y);
        cr.curveTo(x + dx * 0.4, y + up, x + dx * 0.8, y + dy + up * 0.3, x + dx + sway * 0.5, y + dy);
        cr.stroke();
    }
}
