export const meta = {about: 'A short burst of confetti over the whole island. Plays by itself when a task is done.', kind: 'overlay', seconds: 1.5};

export function draw(cr, {w, h, t, c, k}) {
    const hues = [c.clay, c.blush, c.green, c.amber, c.blue, c.ivory];
    for (let i = 0; i < 46; i++) {
        const a = Math.PI * (1 + k.noise(i)), v = 40 + 150 * k.noise(i + 100), fade = 1 - t / 1.5;
        const x = w / 2 + Math.cos(a) * v * (w / 160) * t, y = h * 0.55 + Math.sin(a) * v * 0.35 * t + 90 * t * t;
        const s = 2 + 2.5 * k.noise(i + 200);
        cr.save();
        cr.translate(x, y);
        cr.rotate(t * 9 * (k.noise(i + 300) - 0.5));
        cr.rectangle(-s / 2, -s / 3, s, s * 0.66 * Math.abs(Math.cos(t * 8 + i)) + 0.5);
        k.paint(cr, hues[i % hues.length], fade);
        cr.fill();
        cr.restore();
    }
}
