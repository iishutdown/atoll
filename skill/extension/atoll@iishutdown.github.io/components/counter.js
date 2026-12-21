export const meta = {about: 'A number that rolls up like an odometer. --data \'{"value":1204,"unit":"photos"}\'.', width: 84, card: 34};

export function draw(cr, {w, h, t, data, memory, c, k}) {
    const goal = Number(data.value) || 0;
    memory.shown ??= goal;
    memory.last ??= t;
    memory.shown += (goal - memory.shown) * (1 - Math.exp(-(t - memory.last) * 5));
    memory.last = t;
    const v = Math.abs(goal - memory.shown) < 0.05 ? goal : memory.shown;
    const size = h > 28 ? 24 : 13, cw = size * 0.58;
    const digits = Math.max(1, `${Math.floor(v)}`.length);
    cr.rectangle(0, 0, w, h);
    cr.clip();
    let x = 0;
    for (let i = digits - 1; i >= 0; i--) {
        const place = v / 10 ** i, d = Math.floor(place) % 10, below = i ? (v % 10 ** i) / 10 ** i : place % 1;
        const f = i ? k.clamp((below - (1 - 10 ** -i)) * 10 ** i) : below; // a wheel turns only as the one below it passes 9
        for (const [digit, dy] of [[d, -f], [(d + 1) % 10, 1 - f]]) {
            k.paint(cr, c.ivory, 1 - Math.abs(dy));
            k.text(cr, `${digit}`, x, h / 2 + dy * size * 1.1, size, {bold: true});
        }
        x += cw + (i % 3 === 0 && i ? size * 0.25 : 0);
    }
    k.paint(cr, c.dim);
    k.text(cr, `${data.unit ?? ''}`, x + 4, h / 2, size * 0.8);
}
