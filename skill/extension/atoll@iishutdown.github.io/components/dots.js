export const meta = {about: 'Three bouncing dots. For thinking or waiting for an answer from a service.', width: 26};

export function draw(cr, {w, h, t, color, k}) {
    for (let i = 0; i < 3; i++) {
        const u = Math.max(0, Math.sin(t * 5 - i * 0.8));
        k.dot(cr, w / 2 + (i - 1) * 8, h / 2 + 2 - 5 * u, 2.5);
        k.paint(cr, color, 0.55 + 0.45 * u);
        cr.fill();
    }
}
