export const meta = {about: 'A live line of the latest values, such as speed or temperature. --data \'{"values":[12,40,38],"unit":"MB/s"}\' (send the last 20 to 60 values each time).', width: 64, card: 46};

export function draw(cr, {w, h, t, data, color, c, k}) {
    const v = (data.values ?? []).map(Number).filter(Number.isFinite);
    if (v.length < 2)
        return;
    const lo = Math.min(...v), hi = Math.max(...v), top = 4, bottom = h - 3;
    const label = h > 28 ? `${v.at(-1)} ${data.unit ?? ''}` : '';
    const W = w - 5 - (label ? 74 : 0);
    const pt = i => [2 + i / (v.length - 1) * (W - 2), hi === lo ? h / 2 : k.mix(bottom, top, (v[i] - lo) / (hi - lo))];
    const line = () => {
        cr.moveTo(...pt(0));
        for (let i = 1; i < v.length; i++) {
            const [x0, y0] = pt(i - 1), [x1, y1] = pt(i), m = (x0 + x1) / 2;
            cr.curveTo(m, y0, m, y1, x1, y1);
        }
    };
    line();
    cr.lineTo(pt(v.length - 1)[0], h);
    cr.lineTo(2, h);
    cr.closePath();
    k.paint(cr, color, 0.2);
    cr.fill();
    line();
    cr.setLineWidth(2);
    k.paint(cr, color);
    cr.stroke();
    const [x, y] = pt(v.length - 1);
    k.dot(cr, x, y, 2.5 + Math.sin(t * 5) * 0.8);
    k.paint(cr, c.ivory);
    cr.fill();
    if (label) {
        k.paint(cr, c.ivory);
        k.text(cr, label, w, h / 2, 14, {bold: true, align: 1});
    }
}
