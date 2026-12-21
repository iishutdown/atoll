export const meta = {about: 'Time left as m:ss with a ring that drains. Needs --eta; the clock runs by itself between updates.', width: 62, card: 40};

export function draw(cr, {w, h, t, task, now, color, c, k}) {
    const left = Math.max(0, (task.eta_seconds ?? 0) - (now - task.updated));
    const whole = Math.max(1, (task.updated - task.started) + (task.eta_seconds ?? 0));
    const s = Math.ceil(left), pad = x => `${x}`.padStart(2, '0');
    const label = s >= 3600 ? `${Math.floor(s / 3600)}:${pad(Math.floor(s / 60) % 60)}:${pad(s % 60)}` : `${Math.floor(s / 60)}:${pad(s % 60)}`;
    const r = Math.min(h / 2 - 2, 15), size = h > 28 ? 20 : 12;
    cr.setLineWidth(2.5);
    k.dot(cr, r + 2, h / 2, r - 1.5);
    k.paint(cr, c.track);
    cr.stroke();
    cr.arc(r + 2, h / 2, r - 1.5, -Math.PI / 2, -Math.PI / 2 + 2 * Math.PI * left / whole);
    k.paint(cr, left < 10 ? c.amber : color, left < 10 ? 0.7 + 0.3 * Math.sin(t * 8) : 1);
    cr.stroke();
    k.paint(cr, c.ivory);
    k.text(cr, label, 2 * r + 9, h / 2, size, {bold: true});
}
