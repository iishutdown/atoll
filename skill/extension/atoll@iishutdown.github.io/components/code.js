export const meta = {about: 'Lines of code being typed. For writing or editing files, builds and scripts.', width: 42, card: 30};

export function draw(cr, {w, h, t, color, c, k}) {
    const rows = 3, H = Math.min(h, 28), y0 = (h - H) / 2, turn = Math.floor(t / 2.4), u = (t % 2.4) / 2.4;
    for (let r = 0; r < rows; r++) {
        const seed = turn + r, typing = r === rows - 1, y = y0 + H * (r + 0.7) / (rows + 0.4);
        const slide = k.smooth(u * 5) , yy = y + (1 - slide) * H / (rows + 0.4);
        const full = w * (0.45 + 0.45 * k.noise(seed)), len = typing ? full * k.smooth((u - 0.1) * 1.4) : full;
        const cut = full * (0.25 + 0.3 * k.noise(seed + 50));
        const fade = r === 0 ? 1 - 0.5 * slide : 1;
        if (len > 1) {
            k.pill(cr, 0, yy - 1.5, Math.min(len, cut), 3);
            k.paint(cr, color, fade);
            cr.fill();
        }
        if (len > cut + 3) {
            k.pill(cr, cut + 3, yy - 1.5, len - cut - 3, 3);
            k.paint(cr, c.dim, fade);
            cr.fill();
        }
        if (typing && Math.sin(t * 9) > -0.3) {
            cr.rectangle(len + 3, yy - 3, 2, 6);
            k.paint(cr, c.ivory);
            cr.fill();
        }
    }
}
