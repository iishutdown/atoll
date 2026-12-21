export const meta = {about: 'Files flying from one drive to another. For copying, backups, uploads and downloads. --data \'{"from":"Laptop","to":"PHOTOS"}\' names both ends in the card.', width: 72, card: 34};

export function draw(cr, {w, h, t, p, data, color, c, k}) {
    const y = h / 2, big = h > 28, R = big ? 9 : 5;
    let left = R + 1, right = w - R - 1;
    if (big && data.from) {
        k.paint(cr, c.dim);
        k.text(cr, `${data.from}`, 0, y, 12);
        left += cr.textExtents(`${data.from}`).width + 8;
    }
    if (big && data.to) {
        k.paint(cr, c.dim);
        k.text(cr, `${data.to}`, w, y, 12, {align: 1});
        right -= cr.textExtents(`${data.to}`).width + 8;
    }
    for (let i = 0; i < 5; i++) {
        const u = (t * 0.55 + i / 5) % 1, e = k.smooth(u), s = Math.sin(Math.PI * u) * (big ? 7 : 5);
        k.pill(cr, k.mix(left, right, e) - s / 2, y - s / 2 - Math.sin(Math.PI * u) * (big ? 9 : 4) * (i % 2 ? 1 : -1), s, s, 1.5);
        k.paint(cr, c.blush, Math.sin(Math.PI * u));
        cr.fill();
    }
    cr.setLineWidth(2);
    for (const [x, full] of [[left, 1 - (p ?? 0.5)], [right, p ?? 0.5]]) {
        k.dot(cr, x, y, R);
        k.paint(cr, c.pill);
        cr.fillPreserve();
        k.paint(cr, color);
        cr.stroke();
        k.dot(cr, x, y, (R - 2) * Math.sqrt(full));
        cr.fill();
    }
}
