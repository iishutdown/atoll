// Atoll: one shape in the middle of the top bar, or floating just below it, that morphs between
// idle (icon) -> pill (task) -> card (details, or something the user must do).
import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Pango from 'gi://Pango';
import Shell from 'gi://Shell';
import St from 'gi://St';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import * as PopupMenu from 'resource:///org/gnome/shell/ui/popupMenu.js';
import {Slider} from 'resource:///org/gnome/shell/ui/slider.js';

const CARD = 384;          // card width
const SIZES = [0.75, 2.5]; // smallest and largest size when it floats below the bar; 1 is its size in the bar
const KEEP_FINISHED = 900; // seconds a finished task stays in the right-click menu
const SHOW_DONE = 9;       // seconds a finished task stays in the pill
const STALE = 300;         // no update for this long: other tasks go first
const SETTINGS = GLib.build_filenamev([GLib.get_user_config_dir(), 'atoll.json']);
const CENTER = Clutter.ActorAlign.CENTER;

const now = () => Date.now() / 1000;
const readJson = path => {
    try {
        return JSON.parse(new TextDecoder().decode(GLib.file_get_contents(path)[1]));
    } catch {
        return null;
    }
};
const duration = s => s < 60 ? 'less than a minute' : s < 3600 ? `${Math.round(s / 60)} min`
    : `${Math.floor(s / 3600)} h ${Math.round(s % 3600 / 60)} min`;

// A damped spring; it keeps its speed when the target changes, so interrupted moves stay fluid.
class Spring {
    constructor(value, pull = 330, damping = null) {
        Object.assign(this, {pull, damping, speed: 0});
        this.value = this.target = value;
    }

    step(dt) {
        const damping = this.damping ?? (this.target < this.value ? 34 : 25);
        for (let left = Math.min(dt, 0.05); left > 0; left -= 0.004) {
            const d = Math.min(left, 0.004);
            this.speed += (-this.pull * (this.value - this.target) - damping * this.speed) * d;
            this.value += this.speed * d;
        }
        if (Math.abs(this.speed) < 2 && Math.abs(this.value - this.target) < 0.3) {
            this.value = this.target;
            this.speed = 0;
        }
        return this.value !== this.target;
    }
}

export class Island {
    static async create(ext, dir, version) {
        const lib = await import(`file://${ext.path}/lib.js?v=${version}`);
        const {found, errors} = await lib.loadComponents(ext.path, version);
        return new Island(ext, dir, lib, found, errors);
    }

    constructor(ext, dir, lib, components, errors) {
        Object.assign(this, {ext, dir, lib, components, errors});
        this.settings = {icon: 'atoll', ...readJson(SETTINGS)};
        this.tasks = [];
        this.closed = new Set();   // asks the user folded away
        this.seen = new Set();     // finished tasks the user has looked at
        this.known = new Map();    // id -> last state, to notice starts and finishes
        this.pinned = null;        // task chosen in the right-click menu
        this.canvases = new Set();
        this.overlays = new Set();
        this.timers = new Map();
        this.energy = 0;
        this.zoom = this.settings.float ? this._floatSize() : 1;
        this.theme = St.ThemeContext.get_for_stage(global.stage).scale_factor; // for the panel
        this.scale = this.theme * this.zoom;                                   // for the island

        this._loadCss();
        this._build();
        this._moveClock();
        Main.sessionMode.connectObject('updated', () => this._moveClock(), this);
        Main.layoutManager.connectObject('monitors-changed', () => this._retarget(), this);
        Main.panel.connectObject('notify::height', () => this._retarget(), this);
        global.display.connectObject('in-fullscreen-changed', () => this._retarget(), this);
        Main.overview.connectObject('showing', () => this._retarget(true), 'hiding', () => this._retarget(false), this);
        this._startWatcher();
        this.refresh();
        this._every('tick', 1000, () => this.refresh());
        this._report();
    }

    // The sizes in island.css are for the island in the bar. Larger ones are written out, so that text stays sharp.
    _loadCss() {
        this.css = Gio.File.new_for_path(`${this.ext.path}/island.css`);
        if (this.zoom !== 1) {
            const css = new TextDecoder().decode(this.css.load_contents(null)[1]);
            this.css = Gio.File.new_for_path(`${this.dir}/.island.css`);
            GLib.file_set_contents(this.css.get_path(), css.replace(/([\d.]+)(px|pt)\b/g, (_m, n, unit) => `${n * this.zoom}${unit}`));
        }
        St.ThemeContext.get_for_stage(global.stage).get_theme().load_stylesheet(this.css);
    }

    // ---- building blocks ----
    _build() {
        const panelH = Main.panel.height || 32;
        this.w = new Spring(20);
        this.h = new Spring(panelH - 6);
        // Where it is: its middle, from the middle of the screen, and its top edge.
        const spot = this._spot(46, panelH - 6);
        this.x = new Spring(spot.x, 260, 24);
        this.y = new Spring(spot.y, 260, 24);
        this.space = new St.Widget({reactive: false}); // keeps the room free in the panel
        Main.panel._centerBox.add_child(this.space);

        this.isle = new St.Widget({style_class: 'ci-isle', reactive: true, track_hover: true, clip_to_allocation: true,
            can_focus: true, accessible_name: 'Claude', layout_manager: new Clutter.FixedLayout()});
        this.row = new St.BoxLayout({style_class: 'ci-row'});
        this.icon = this._canvas(this.settings.icon, 20, 20, 'atoll');
        // A picture file chosen by the user (pick_icon.py) stands in for the drawn icon.
        this.picture = new St.Icon({style_class: 'ci-picture', icon_size: Math.round(20 * this.zoom), y_align: CENTER, x_align: CENTER,
            fallback_icon_name: 'image-missing-symbolic', visible: false});
        this.picture.set_pivot_point(0.5, 0.5);
        this.title = new St.Label({style_class: 'ci-title', y_align: CENTER, x_expand: true});
        this.title.clutter_text.ellipsize = Pango.EllipsizeMode.END;
        this.slot = new St.Bin({y_align: CENTER});
        this.short = new St.Label({style_class: 'ci-short', y_align: CENTER});
        this.more = new St.Label({style_class: 'ci-more', y_align: CENTER});
        this.unseen = new St.Widget({style_class: 'ci-unseen', y_align: CENTER, visible: false});
        for (const a of [this.icon, this.picture, this.title, this.slot, this.short, this.more, this.unseen])
            this.row.add_child(a);
        this._applyIcon();
        this.card = new St.BoxLayout({style_class: 'ci-card', orientation: Clutter.Orientation.VERTICAL, visible: false, opacity: 0});
        this.isle.add_child(this.row);
        this.isle.add_child(this.card);
        // Floating, it stays above fullscreen windows too. In the bar, it hides with the bar.
        Main.layoutManager.addTopChrome(this.isle, {trackFullscreen: !this.settings.float});
        this.isle.set_pivot_point(0.5, 0);
        // A fullscreen video or game is otherwise sent straight to the screen after a moment, without what is drawn above it.
        if (this.settings.float) {
            global.compositor.disable_unredirect();
            this.redirects = true;
        }

        this.isle.connect('notify::hover', () => this._hover());
        this.isle.connect('button-press-event', (_a, ev) => {
            if (ev.get_button() === Clutter.BUTTON_SECONDARY) {
                this._openMenu();
                return Clutter.EVENT_STOP;
            }
            this.pressed = ev.get_button() === Clutter.BUTTON_PRIMARY;
            if (this.pressed && this.settings.float && !this.inOverview)
                this._hold(ev);
            this._retarget();
            return Clutter.EVENT_PROPAGATE;
        });
        this.isle.connect('motion-event', (_a, ev) => this.held ? this._drag(ev) : Clutter.EVENT_PROPAGATE);
        this.isle.connect('button-release-event', (_a, ev) => {
            const click = this.pressed && ev.get_button() === Clutter.BUTTON_PRIMARY;
            this.pressed = false;
            if (this._drop())
                return Clutter.EVENT_STOP;
            this._retarget();
            if (click)
                this.openClaude(this.task);
            return click ? Clutter.EVENT_STOP : Clutter.EVENT_PROPAGATE;
        });
        this.isle.connect('key-press-event', (_a, ev) => {
            const key = ev.get_key_symbol();
            if (key === Clutter.KEY_Return || key === Clutter.KEY_space)
                this.openClaude(this.task);
            else if (key === Clutter.KEY_Menu)
                this._openMenu();
            else
                return Clutter.EVENT_PROPAGATE;
            return Clutter.EVENT_STOP;
        });
        Main.ctrlAltTabManager.addGroup(this.isle, 'Claude', 'dialog-information-symbolic');

        this.menuManager = new PopupMenu.PopupMenuManager(this.isle);
        this.clockwork = new Clutter.Timeline({actor: this.isle, duration: 1000, repeat_count: -1});
        this.clockwork.connect('new-frame', () => this._frame(this.clockwork.get_delta() / 1000));
    }

    // A drawing area running one component. Errors switch the component off instead of breaking the island.
    _canvas(name, w, h, fallback = 'bar') {
        const S = this.scale;
        const area = new St.DrawingArea({width: Math.round(w * S), height: Math.round(h * S), y_align: CENTER, x_align: CENTER});
        area.component = name;
        area.t = 0;
        area.memory = {};
        area.connect('repaint', () => {
            const comp = this.components.get(area.component) ?? this.components.get(fallback);
            const cr = area.get_context(), [pw, ph] = area.get_surface_size();
            try {
                cr.scale(S, S);
                if (area.seconds) { // overlays stay inside the island's rounded shape
                    this.lib.k.pill(cr, 0, 0, pw / S, ph / S, Math.min(ph / S / 2, 24));
                    cr.clip();
                }
                comp?.draw(cr, this._drawInfo(area, pw / S, ph / S, comp));
            } catch (e) {
                logError(e, `Atoll component ${comp?.name}`);
                this.components.delete(comp?.name);
                this.errors[comp?.name] = `${e}`;
                this._report();
            } finally {
                cr.$dispose();
            }
        });
        area.connect('destroy', () => {
            this.canvases.delete(area);
            this.overlays.delete(area);
        });
        this.canvases.add(area);
        return area;
    }

    _drawInfo(area, w, h, comp) {
        const task = area.task ?? this.task, {k, colors, stateColor} = this.lib;
        const goal = this._part(task);
        const icon = comp.kind === 'icon';
        return {w, h, t: area.t, now: now(), p: goal === null ? null : area.p ??= goal, task: task ?? {}, data: task?.data ?? {},
            state: task?.state ?? 'idle', energy: this.energy, memory: area.memory, c: colors, k,
            color: icon && !['action', 'failed'].includes(task?.state) ? colors.clay : stateColor(task?.state)};
    }

    _part(t) {
        return !t ? null : t.state !== 'running' ? 1 : typeof t.percent === 'number' ? t.percent / 100 : null;
    }

    // ---- animation clock: runs only while something moves ----
    _frame(dt) {
        const moving = [this.w.step(dt), this.h.step(dt)].some(Boolean) || !this._placed;
        const travels = [this.x.step(dt), this.y.step(dt)].some(Boolean);
        if (moving || travels || this.travelled)
            this._place(travels);
        this.travelled = travels; // one more time at the end, on whole pixels
        const busy = this.task?.state === 'running' || this.task?.state === 'action';
        const goal = busy ? 1 : this.isle.hover || this.twinkle ? 0.8 : 0;
        this.energy += (goal - this.energy) * (1 - Math.exp(-dt * 6));
        if (Math.abs(goal - this.energy) < 0.01)
            this.energy = goal;
        if (this.picture.visible) { // a picture can't be redrawn, so it breathes with the energy instead
            this.breath = ((this.breath ?? 0) + dt * 3) % (2 * Math.PI);
            this.picture.scale_x = this.picture.scale_y = 1 + 0.07 * this.energy * Math.sin(this.breath);
        }
        this.wait = (this.wait ?? 0) + dt;
        const alive = busy || this.energy > 0;
        if (this.wait >= 1 / 62) { // 60 drawings a second are plenty, also on faster screens
            for (const a of this.canvases) {
                a.t += this.wait;
                const part = this._part(a.task ?? this.task);
                a.p = part === null ? undefined : (a.p ?? 0) + (part - (a.p ?? 0)) * (1 - Math.exp(-this.wait * 7));
                if (a.mapped)
                    a.queue_repaint();
                if (a.seconds && a.t > a.seconds)
                    a.destroy();
            }
            this.wait = 0;
        }
        if (!moving && !travels && !alive && !this.overlays.size)
            this.clockwork.stop();
    }

    _wake() {
        if (!St.Settings.get().enable_animations) {
            for (const s of [this.w, this.h, this.x, this.y])
                Object.assign(s, {value: s.target, speed: 0});
            this._place();
        }
        if (!this.clockwork.is_playing())
            this.clockwork.start();
    }

    _place(travels = false) {
        const m = Main.layoutManager.primaryMonitor;
        if (!m)
            return;
        this._placed = true;
        const S = this.scale, w = 2 * Math.round(this.w.value * S / 2), h = Math.round(this.h.value * S);
        this.isle.set_size(w, h);
        // Between two pixels while it travels, so that slow moves don't stutter.
        const px = v => travels ? v : Math.round(v);
        this.isle.set_position(px(m.x + (m.width - w) / 2 + this.x.value * this.theme), px(m.y + this.y.value * this.theme));
        if (this.carried) { // it stretches a little in the direction it is carried
            const pull = v => Math.min(0.07, Math.abs(v) / 40000), dx = pull(this.x.speed), dy = pull(this.y.speed);
            this.isle.set_scale(1 + dx - dy * 0.6, 1 + dy - dx * 0.6);
            if (!travels && !this.held) {
                this.isle.set_scale(1, 1);
                this.carried = false;
            }
        }
        this.isle.style = `border-radius: ${Math.round(Math.min(h / S / 2, 24) * this.zoom)}px;`;
        const rw = Math.round(this.rowW * S), rh = Math.round(this.rowH * S), cw = Math.round(CARD * S);
        this.row.set_size(rw, rh);
        // The icon stays near the left edge while the shape grows or shrinks, so the text is uncovered from there.
        this.row.set_position(Math.round(Math.max(12 * S, Math.min(20 * S, (w - rw) / 2))), Math.round(Math.max(0, Math.min(6 * S, (h - rh) / 2)) - S));
        this.card.set_width(cw);
        this.card.set_position(Math.round((w - cw) / 2), rh + Math.round(8 * S));
        for (const o of this.overlays)
            o.set_size(w, h);
    }

    // Where the island belongs, for a size in its own units: in the bar, right below it, or where the user dragged it.
    _spot(w, h) {
        const m = Main.layoutManager.primaryMonitor, bar = Main.panel.height / this.theme, at = this.settings.float_at;
        if (!this.settings.float || this.inOverview)
            return {x: 0, y: 3};
        if (!m || !Number.isFinite(at?.x) || !Number.isFinite(at?.y))
            return {x: 0, y: bar};
        return this._inside((at.x - 0.5) * m.width / this.theme, at.y * m.height / this.theme, w, h);
    }

    // Keeps all of it on the screen, also when it opens near an edge.
    _inside(x, y, w, h) {
        const m = Main.layoutManager.primaryMonitor, bar = Main.panel.height / this.theme;
        const side = Math.max(0, (m.width / this.theme - w * this.zoom) / 2 - 4), low = m.height / this.theme - h * this.zoom - 4;
        return {x: Math.max(-side, Math.min(side, x)), y: Math.max(bar, Math.min(low, y))};
    }

    // ---- dragging, when it floats ----
    // The pointer, measured like the island's own place: from the middle of the screen's top edge.
    _pointer(ev) {
        const [x, y] = ev.get_coords(), m = Main.layoutManager.primaryMonitor;
        return [(x - m.x - m.width / 2) / this.theme, (y - m.y) / this.theme];
    }

    _hold(ev) {
        this._cancel('peek');
        const [x, y] = this._pointer(ev);
        // The grab keeps the pointer's moves coming when it gets ahead of the island.
        this.held = {x, y, dx: x - this.x.value, dy: y - this.y.value, grab: global.stage.grab(this.isle)};
    }

    _drag(ev) {
        const [x, y] = this._pointer(ev), held = this.held;
        if (!held.moved) {
            if (Math.hypot(x - held.x, y - held.y) < 6)
                return Clutter.EVENT_STOP;
            held.moved = this.carried = true;
            for (const s of [this.x, this.y])
                Object.assign(s, {pull: 1600, damping: 64}); // close to the pointer
            if (this.open === 'hover')
                this._setOpen(false);
        }
        // The pointer stays on the island, also when the open card closed under it.
        const w = this.w.target, h = this.h.target, reach = Math.max(0, w * this.zoom / 2 - 12);
        const spot = this._inside(x - Math.max(-reach, Math.min(reach, held.dx)),
            y - Math.min(held.dy, h * this.zoom - 6), w, h);
        this.x.target = spot.x;
        this.y.target = spot.y;
        this._wake();
        return Clutter.EVENT_STOP;
    }

    // Lets go. Returns whether it was a drag, and not a click.
    _drop() {
        const held = this.held;
        if (!held)
            return false;
        this.held = null;
        held.grab.dismiss();
        if (!held.moved)
            return false;
        for (const s of [this.x, this.y])
            Object.assign(s, {pull: 260, damping: 24}); // settles softly
        const m = Main.layoutManager.primaryMonitor, x = this.x.target, y = this.y.target;
        if (Math.abs(x) < 50 && y - Main.panel.height / this.theme < 30) // let go near its own place: it snaps back
            delete this.settings.float_at;
        else
            this.settings.float_at = {x: 0.5 + x * this.theme / m.width, y: y * this.theme / m.height};
        this._save();
        this._retarget();
        return true;
    }

    _floatSize() {
        const size = Number(this.settings.float_size) || 1.5;
        return Math.max(SIZES[0], Math.min(SIZES[1], size));
    }

    _setFloat(on) {
        this.settings.float = on;
        this._save();
        this._rebuild();
    }

    // While the slider moves, the island is only stretched. It is built again, with sharp text, once the menu closes.
    _setFloatSize(size) {
        this.settings.float_size = Math.round(size * 20) / 20;
        this._save();
        const stretch = this._floatSize() / this.zoom;
        this.isle.remove_all_transitions();
        this.isle.set_scale(stretch, stretch);
    }

    _save() {
        GLib.file_set_contents(SETTINGS, JSON.stringify(this.settings));
    }

    // Everything gets another size, so the island is made again. Not inside the menu's own events: it hangs from the island.
    _rebuild() {
        this._after('rebuild', 1, () => {
            const ext = this.ext;
            ext._unload();
            ext._load();
        });
    }

    // Works out how big the island should be now, and lets the springs take it there.
    _retarget(inOverview = this.inOverview ?? Main.overview.visible) {
        const S = this.scale, base = Main.panel.height / this.theme - 6, t = this.task;
        this.rowH = Math.min(base, 28);
        this.row.set_size(-1, -1);
        if (t?.state === 'running')
            this.slot.visible = true;
        const natural = this.row.get_preferred_width(-1)[1] / S;
        const pill = t || this.unseen.visible ? Math.ceil(natural) + 24 : 46;
        this.rowW = this.open ? CARD - 36 : t || this.unseen.visible ? pill - 24 : 20;
        if (this.open && this.drawnBelow)
            this.slot.visible = false;
        this.space.set_width((pill + 8) * this.theme);
        const lift = this.pressed ? -4 : this.isle.hover ? 1 : 0;
        if (this.open) {
            this.w.target = CARD;
            this.h.target = this.rowH + 8 + this.card.get_preferred_height(CARD * S)[1] / S;
        } else {
            this.w.target = pill + (lift > 0 ? 14 : lift);
            this.h.target = base + (lift > 0 ? 4 : lift / 2);
        }
        // The overview has its search box below the bar, so then the island goes into the bar.
        if (this.inOverview !== inOverview)
            this.isle.ease({scale_x: inOverview ? 1 / this.zoom : 1, scale_y: inOverview ? 1 / this.zoom : 1, duration: 250, mode: Clutter.AnimationMode.EASE_OUT_QUAD});
        this.inOverview = inOverview;
        if (!this.held?.moved) {
            const spot = this._spot(this.w.target, this.h.target);
            this.x.target = spot.x;
            this.y.target = spot.y;
        }
        // Notifications appear in the middle, right below the bar, or at the screen's edge over a fullscreen window.
        // They go below the island when it is there.
        const bar = Main.panel.height, top = this.y.target * this.theme - bar;
        const inTheWay = this.settings.float && !inOverview && top < 100 * this.theme
            && Math.abs(this.x.target) < 270 + this.w.target * this.zoom / 2;
        const edge = Main.layoutManager.primaryMonitor?.inFullscreen ? bar : 0;
        Main.messageTray.translation_y = inTheWay ? edge + top + (this.h.target + 4) * S : 0;
        this._placed = false;
        this._wake();
    }

    // ---- which task is shown ----
    changed() {
        this._after('change', 60, () => this.refresh());
    }

    _read() {
        const tasks = [], n = now();
        let dir;
        try {
            dir = GLib.Dir.open(this.dir, 0);
        } catch {
            return tasks;
        }
        for (let f = dir.read_name(); f !== null; f = dir.read_name()) {
            const t = f.endsWith('.json') && !f.startsWith('.') ? readJson(`${this.dir}/${f}`) : null;
            if (t?.id && (['running', 'action'].includes(t.state) || n - t.updated < KEEP_FINISHED))
                tasks.push(t);
        }
        dir.close();
        // A task reported by a script says more than "that conversation is busy", so it replaces it.
        const covered = new Set(tasks.filter(t => t.source !== 'claude' && t.state === 'running' && n - t.updated < STALE).map(t => t.session));
        return tasks.filter(t => t.source !== 'claude' || t.state === 'action' || !covered.has(t.session))
            .sort((a, b) => b.started - a.started);
    }

    _rank(t) {
        const age = now() - t.updated;
        if (t.state === 'action')
            return t.nonce ? 0 : 1;
        if (t.id === this.pinned && (t.state === 'running' || now() - this.pinnedAt < SHOW_DONE))
            return 2;
        if (t.state === 'running')
            return t.source === 'claude' ? 5 : age > STALE ? 6 : 4;
        return age < SHOW_DONE && !this.seen.has(this._key(t)) ? t.state === 'failed' ? 2.5 : 3 : 9;
    }

    _key(t) {
        return `${t.id}@${t.updated}`;
    }

    refresh() {
        this.tasks = this._read();
        const pin = this.tasks.find(t => t.id === this.pinned);
        if (!pin || (pin.state !== 'running' && now() - this.pinnedAt > SHOW_DONE))
            this.pinned = null;
        const best = this.tasks.map(t => [this._rank(t), t]).sort((a, b) => a[0] - b[0])[0];
        const task = best && best[0] < 9 ? best[1] : null;
        for (const t of this.tasks) {
            const before = this.known.get(t.id);
            this.known.set(t.id, t.state);
            if (this.started && t === task && t.state !== before) {
                if (t.state === 'done')
                    this.play('confetti');
                else if (t.state === 'running')
                    this.play('sweep');
                else
                    this._shake();
            }
        }
        for (const id of this.known.keys()) {
            if (!this.tasks.some(t => t.id === id))
                this.known.delete(id);
        }
        this.started = true;
        this._show(task);
    }

    _shorts(t) {
        if (t.state !== 'running')
            return {done: 'Done', failed: 'Stopped', action: 'Your turn'}[t.state];
        if (typeof t.percent === 'number')
            return `${Math.floor(t.percent)}%`;
        return t.steps ? `${t.steps.done}/${t.steps.total}` : '';
    }

    _visual(t) {
        const wanted = t.show && this.components.get(t.show)?.kind === 'visual' ? t.show : null;
        return wanted ?? (typeof t.percent === 'number' ? 'bar' : t.steps ? 'steps' : 'wave');
    }

    _show(t) {
        const switched = t?.id !== this.task?.id;
        this.task = t;
        const finished = this.tasks.filter(x => ['done', 'failed'].includes(x.state) && x.source !== 'claude' && !this.seen.has(this._key(x)));
        this.unseen.visible = !t && finished.length > 0;
        this.unseen.style_class = `ci-unseen ${finished.some(x => x.state === 'failed') ? 'failed' : ''}`;
        this.picture.style = `color: ${['action', 'failed'].includes(t?.state) ? this.lib.stateColor(t.state) : this.lib.colors.clay};`;
        this.isle.remove_style_class_name('action');
        this.isle.remove_style_class_name('done');
        this.isle.remove_style_class_name('failed');
        for (const a of [this.title, this.slot, this.short])
            a.visible = !!t;
        const others = this.tasks.filter(x => x.id !== t?.id && ['running', 'action'].includes(x.state)).length;
        this.more.visible = !!t && others > 0;
        this.more.text = `+${others}`;
        if (!t)
            this.title.text = this.title.wanted = '';
        if (t) {
            if (t.state !== 'running')
                this.isle.add_style_class_name(t.state);
            this._roll(this.title, t.title);
            this._roll(this.short, this._shorts(t));
            this.short.visible = !!this.short.text;
            const visual = t.state === 'running' ? this._visual(t) : null;
            if (visual !== this.slot.child?.component || switched) {
                this.slot.child?.destroy();
                if (visual) {
                    this.slot.child = this._canvas(visual, this.components.get(visual)?.width ?? 64, Math.min(26, Main.panel.height / this.theme - 6));
                    this.slot.child.set({opacity: 0, scale_x: 0.6, scale_y: 0.6});
                    this.slot.child.set_pivot_point(0.5, 0.5);
                    this.slot.child.ease({opacity: 255, scale_x: 1, scale_y: 1, duration: 320, mode: Clutter.AnimationMode.EASE_OUT_BACK});
                }
            }
            this.slot.visible = !!visual;
            this.drawnBelow = !!this.components.get(visual)?.card; // the open card shows it larger
        }
        this.isle.accessible_name = t ? `Claude: ${t.title}, ${this._shorts(t) || 'working'}` : 'Claude';

        const asks = t?.nonce && t.state === 'action' && !this.closed.has(t.nonce);
        if (asks)
            this._setOpen(true, 'ask');
        else if (this.open === 'ask' || !this._cardTasks().length)
            this._setOpen(false);
        if (this.open)
            this._fillCard();
        this._retarget();
        this._twinkling(!t);
    }

    // Text changes roll upwards instead of jumping.
    _roll(label, text = '') {
        if (label.wanted === text)
            return;
        const first = !label.text || !label.visible || !this.task;
        label.wanted = text;
        if (first || label === this.short) {
            label.text = text;
            return;
        }
        label.ease({opacity: 0, translation_y: -7, duration: 110, mode: Clutter.AnimationMode.EASE_IN_QUAD, onComplete: () => {
            label.text = label.wanted;
            label.translation_y = 8;
            label.ease({opacity: 255, translation_y: 0, duration: 220, mode: Clutter.AnimationMode.EASE_OUT_BACK});
            this._retarget();
        }});
    }

    _twinkling(idle) {
        if (idle === this.timers.has('twinkle'))
            return;
        if (!idle) {
            this._cancel('twinkle');
            return;
        }
        this._every('twinkle', 14000, () => {
            this.twinkle = true;
            this._wake();
            this._after('twinkle-end', 1300, () => (this.twinkle = false));
        });
    }

    // ---- the card ----
    _cardTasks() {
        return this.task ? [this.task] : this.tasks.filter(t => ['done', 'failed'].includes(t.state) && t.source !== 'claude').slice(0, 3);
    }

    _setOpen(open, why = true) {
        open = open ? why : false;
        if (this.open === open)
            return;
        this.open = open;
        this.card.remove_all_transitions();
        if (open) {
            this.cardKey = null;
            this._fillCard();
            this.card.show();
            this.card.ease({opacity: 255, duration: 260, delay: 70, mode: Clutter.AnimationMode.EASE_OUT_QUAD});
        } else {
            this.card.ease({opacity: 0, duration: 110, mode: Clutter.AnimationMode.EASE_OUT_QUAD, onComplete: () => this.card.hide()});
        }
        this._retarget();
    }

    _times(t) {
        const n = now();
        if (t.state !== 'running')
            return t.state === 'action' ? '' : `${t.state === 'done' ? 'Finished' : 'Stopped'} ${n - t.updated < 60 ? 'just now' : `${duration(n - t.updated)} ago`}`;
        const parts = [`Running for ${duration(n - t.started)}`];
        if (t.eta_seconds)
            parts.push(`about ${duration(Math.max(0, t.eta_seconds - (n - t.updated)))} left`);
        if (t.source !== 'claude' && n - t.updated > STALE)
            parts.push(`no news for ${duration(n - t.updated)}, it may have stopped`);
        return parts.join(', ');
    }

    _fillCard() {
        const list = this._cardTasks();
        const others = this.task ? this.tasks.filter(x => x.id !== this.task.id && ['running', 'action'].includes(x.state)) : [];
        const key = JSON.stringify([list.map(t => [t.id, t.title, t.detail, t.state, t.show, t.steps, t.nonce, t.buttons, t.percent === null]), others.map(t => t.title)]);
        if (key !== this.cardKey) {
            this.cardKey = key;
            this.card.destroy_all_children();
            this.times = [];
            for (const t of list)
                this._cardFor(t);
            if (others.length)
                this._text(`Also running: ${others.map(t => t.title).join(', ')}. Right-click to switch.`, 'ci-dim');
        }
        for (const [label, id] of this.times) {
            const t = list.find(x => x.id === id);
            label.text = this._times(t);
            label.visible = !!label.text;
        }
        for (const a of this.card.get_children())
            a.task &&= list.find(x => x.id === a.task.id);
    }

    _text(text, style = 'ci-line') {
        const label = new St.Label({style_class: style, text});
        label.clutter_text.set({line_wrap: true, line_wrap_mode: Pango.WrapMode.WORD_CHAR, ellipsize: Pango.EllipsizeMode.NONE});
        this.card.add_child(label);
        return label;
    }

    _cardFor(t) {
        if (!this.task || t.title.length > 24)
            this._text(t.title, 'ci-step now');
        if (t.state === 'running') {
            const visual = this._visual(t), tall = this.components.get(visual)?.card;
            if (tall) {
                const area = this._canvas(visual, CARD - 36, tall);
                area.task = t;
                this.card.add_child(area);
            }
        }
        for (const line of (t.detail || '').split('\n').filter(Boolean).slice(0, 12))
            this._text(line);
        const items = t.steps?.items ?? [];
        const at = Math.max(0, Math.min(items.length - 6, items.findIndex(s => s.state !== 'done') - 2));
        for (const s of items.slice(at, at + 6))
            this._text(`${{done: '✓', now: '✱'}[s.state] ?? '○'}  ${s.text}`, `ci-step ${s.state}`);
        this.times.push([this._text('', 'ci-dim'), t.id]);
        if (t.state === 'action' && t.nonce) {
            const row = new St.BoxLayout({style_class: 'ci-buttons'});
            const add = (label, main, act) => {
                const b = new St.Button({style_class: `ci-btn ${main ? 'main' : ''}`, label, x_expand: true, can_focus: true, reactive: true});
                // Handled here so that the press never reaches the island underneath, which would open Claude.
                b.connect('button-press-event', () => Clutter.EVENT_STOP);
                b.connect('button-release-event', () => (act(), Clutter.EVENT_STOP));
                b.connect('key-press-event', (_b, ev) => {
                    if (![Clutter.KEY_Return, Clutter.KEY_space].includes(ev.get_key_symbol()))
                        return Clutter.EVENT_PROPAGATE;
                    act();
                    return Clutter.EVENT_STOP;
                });
                row.add_child(b);
            };
            (t.buttons ?? []).forEach((b, i) => add(b.label, i === 0, () => {
                GLib.file_set_contents(`${this.dir}/${t.id}.answer`, JSON.stringify({nonce: t.nonce, key: b.key}));
                this._fold(t);
            }));
            add('Hide', false, () => this._fold(t));
            this.card.add_child(row);
        }
    }

    _fold(t) {
        this.closed.add(t.nonce);
        // Not inside the button's own event: closing destroys that button.
        this._after('fold', 1, () => this.refresh());
    }

    // ---- interaction ----
    _hover() {
        if (this.held)
            return;
        this._cancel('peek');
        if (this.isle.hover) {
            if (!this.menu?.isOpen) {
                this._after('peek', 550, () => {
                    if (!this._cardTasks().length)
                        return;
                    if (this.task?.nonce)
                        this.closed.delete(this.task.nonce);
                    this._setOpen(true, this.task?.nonce && this.task.state === 'action' ? 'ask' : 'hover');
                    this._cardTasks().forEach(t => this.seen.add(this._key(t)));
                });
            }
        } else {
            this.pressed = false;
            if (this.open === 'hover')
                this._after('peek', 220, () => (this._setOpen(false), this.refresh()));
        }
        this._retarget();
    }

    _shake() {
        this.isle.remove_transition('translation_x');
        const t = Clutter.KeyframeTransition.new('translation_x');
        t.set({duration: 420, removeOnComplete: true, remove_on_complete: true});
        t.set_from(0);
        t.set_to(0);
        t.set_key_frames([0.2, 0.4, 0.6, 0.8]);
        t.set_values([-7, 6, -4, 2]);
        if (St.Settings.get().enable_animations)
            this.isle.add_transition('translation_x', t);
    }

    play(name) {
        const comp = this.components.get(name);
        if (comp?.kind !== 'overlay' || !St.Settings.get().enable_animations)
            return false;
        const area = this._canvas(name, 10, 10);
        area.seconds = comp.seconds ?? 1;
        this.overlays.add(area);
        this.isle.add_child(area);
        this._placed = false;
        this._wake();
        return true;
    }

    command(c) {
        if (c.cmd === 'play')
            this._report({played: this.play(c.name) ? c.name : null, nonce: c.nonce});
        else if (c.cmd === 'pin') {
            this._pin(c.name || null);
        } else if (c.cmd === 'icon') { // pick_icon.py changed the settings file
            this.settings = {icon: 'atoll', ...readJson(SETTINGS)};
            this._applyIcon();
            this._retarget();
            this._report({icon: this.picture.visible ? 'file' : this.icon.component, nonce: c.nonce});
        }
    }

    // A running task stays pinned until it ends; a finished one is only shown for a moment.
    _pin(id) {
        this.pinned = id;
        this.pinnedAt = now();
        this.refresh();
    }

    openClaude(task) {
        const app = Shell.AppSystem.get_default().lookup_app('com.anthropic.Claude.desktop');
        if (!app)
            return;
        const uri = task?.host ? `claude://code/continue?session=${encodeURIComponent(task.host)}&source=desktop_action`
            : 'claude://code/main-window?source=desktop_action';
        if (app.get_windows().length)
            app.activate(); // brings the window forward at once; the link then opens the conversation
        try {
            app.app_info.launch_uris([uri], global.create_app_launch_context(0, -1));
        } catch (e) {
            logError(e, 'Atoll');
            app.activate();
        }
        if (task && task.state !== 'running')
            this.seen.add(this._key(task));
        if (this.open === 'hover')
            this._setOpen(false);
    }

    _openMenu() {
        this._cancel('peek');
        if (this.open === 'hover')
            this._setOpen(false);
        for (const s of [this.w, this.h, this.x, this.y]) // the menu hangs from where the island is, so finish moving first
            Object.assign(s, {value: s.target, speed: 0});
        this._place();
        this.menu?.destroy();
        // It hangs from a copy of the island's outline, so that it stays still while the size slider changes the island.
        this.anchor?.destroy();
        this.anchor = new St.Widget({x: this.isle.x, y: this.isle.y, width: this.isle.width, height: this.isle.height});
        Main.uiGroup.add_child(this.anchor);
        const menu = this.menu = new PopupMenu.PopupMenu(this.anchor, 0.5, St.Side.TOP);
        this.menuManager.addMenu(menu);
        Main.uiGroup.add_child(menu.actor);
        menu.actor.hide();
        const pick = (text, on, act) => {
            const item = new PopupMenu.PopupMenuItem(text);
            item.setOrnament(on ? PopupMenu.Ornament.DOT : PopupMenu.Ornament.NONE);
            item.connect('activate', act);
            menu.addMenuItem(item);
        };
        const live = this.tasks.filter(t => ['running', 'action'].includes(t.state));
        const old = this.tasks.filter(t => !live.includes(t) && t.source !== 'claude');
        const choose = id => () => {
            this._pin(id);
        };
        menu.addMenuItem(new PopupMenu.PopupSeparatorMenuItem(live.length ? 'Show on the island' : 'Claude is not working on anything'));
        for (const t of live)
            pick(`${t.title}${this._shorts(t) ? `  ·  ${this._shorts(t)}` : ''}`, t.id === this.pinned, choose(t.id));
        if (live.length)
            pick('Choose for me', !this.pinned, choose(null));
        if (old.length) {
            menu.addMenuItem(new PopupMenu.PopupSeparatorMenuItem('Finished'));
            for (const t of old.slice(0, 5))
                pick(`${t.title}  ·  ${this._shorts(t)}`, t.id === this.pinned, choose(t.id));
            menu.addAction('Clear finished', () => {
                for (const t of old)
                    GLib.unlink(`${this.dir}/${t.id}.json`);
                this.refresh();
            });
        }
        menu.addMenuItem(new PopupMenu.PopupSeparatorMenuItem('Icon'));
        for (const c of this.components.values()) {
            if (c.kind !== 'icon')
                continue;
            pick(c.name[0].toUpperCase() + c.name.slice(1), this.settings.icon === c.name, () => this._setIcon(c.name));
        }
        if (this._pictureFile())
            pick('Your picture', this.settings.icon === 'file', () => this._setIcon('file'));
        menu.addAction('Choose a picture…', () => this._choosePicture());
        menu.addMenuItem(new PopupMenu.PopupSeparatorMenuItem('Position'));
        const float = new PopupMenu.PopupMenuItem('Float below the top bar');
        float.setOrnament(this.settings.float ? PopupMenu.Ornament.CHECK : PopupMenu.Ornament.NONE);
        float.connect('activate', () => this._setFloat(!this.settings.float));
        menu.addMenuItem(float);
        const row = new PopupMenu.PopupBaseMenuItem({activate: false, reactive: !!this.settings.float, can_focus: false});
        const slider = new Slider((this._floatSize() - SIZES[0]) / (SIZES[1] - SIZES[0]));
        slider.set({x_expand: true, accessible_name: 'Size when floating', reactive: !!this.settings.float, can_focus: !!this.settings.float});
        const percent = new St.Label({y_align: CENTER, text: `${Math.round(this._floatSize() * 100)}%`});
        slider.connect('notify::value', () => {
            this._setFloatSize(SIZES[0] + slider.value * (SIZES[1] - SIZES[0]));
            percent.text = `${Math.round(this._floatSize() * 100)}%`;
        });
        row.add_child(new St.Label({y_align: CENTER, text: 'Size'}));
        row.add_child(slider);
        row.add_child(percent);
        if (!this.settings.float)
            row.opacity = 110; // only the floating island has a size to choose
        menu.addMenuItem(row);
        if (this.settings.float && this.settings.float_at) {
            menu.addAction('Back to the middle', () => {
                delete this.settings.float_at;
                this._save();
                this._retarget();
            });
        }
        menu.addMenuItem(new PopupMenu.PopupSeparatorMenuItem());
        menu.addAction('Open Claude', () => this.openClaude(null));
        menu.connect('open-state-changed', (_m, open) => {
            if (open)
                return;
            this._hover();
            if (this.settings.float && this._floatSize() !== this.zoom)
                this._rebuild();
        });
        menu.open();
    }

    // ---- the icon: a drawn component, or a picture file ----
    _pictureFile() {
        const f = this.settings.icon_file;
        return typeof f === 'string' && GLib.file_test(f, GLib.FileTest.IS_REGULAR) ? f : null;
    }

    _applyIcon() {
        const file = this.settings.icon === 'file' ? this._pictureFile() : null;
        if (file)
            this.picture.gicon = new Gio.FileIcon({file: Gio.File.new_for_path(file)});
        this.picture.visible = !!file;
        this.picture.scale_x = this.picture.scale_y = 1;
        this.icon.visible = !file;
        const name = this.components.get(this.settings.icon)?.kind === 'icon' ? this.settings.icon : 'atoll';
        if (!file && this.icon.component !== name) {
            this.icon.component = name;
            this.icon.memory = {};
        }
        this.icon.queue_repaint();
    }

    _setIcon(name) {
        this.settings.icon = name;
        this._save();
        this._applyIcon();
        this._retarget();
    }

    // The desktop's file chooser runs in a helper, which copies the file and then sends the `icon` command.
    _choosePicture() {
        try {
            Gio.Subprocess.new(['python3', `${this.ext.path}/pick_icon.py`, '--choose'],
                Gio.SubprocessFlags.STDOUT_SILENCE | Gio.SubprocessFlags.STDERR_SILENCE);
        } catch (e) {
            logError(e, 'Atoll');
        }
    }

    // ---- the date and time move to the left ----
    _moveClock() {
        const clock = Main.panel.statusArea.dateMenu?.container;
        if (clock?.get_parent() === Main.panel._centerBox) {
            Main.panel._centerBox.remove_child(clock);
            Main.panel._leftBox.add_child(clock);
        }
    }

    _restoreClock() {
        const clock = Main.panel.statusArea.dateMenu?.container;
        if (clock?.get_parent() === Main.panel._leftBox) {
            Main.panel._leftBox.remove_child(clock);
            Main.panel._centerBox.insert_child_at_index(clock, 0);
        }
    }

    // ---- the helper that notices what Claude is doing ----
    _startWatcher() {
        try {
            this.watcher = Gio.Subprocess.new(['python3', `${this.ext.path}/watch-claude.py`, this.dir],
                Gio.SubprocessFlags.STDOUT_SILENCE | Gio.SubprocessFlags.STDERR_SILENCE | Gio.SubprocessFlags.STDIN_PIPE);
        } catch (e) {
            logError(e, 'Atoll');
        }
    }

    _report(extra = {}) {
        this.ext.report({ok: true, components: [...this.components.values()].map(({name, kind, about}) => ({name, kind, about})), errors: this.errors, ...extra});
    }

    _every(name, ms, act) {
        this._cancel(name);
        this.timers.set(name, GLib.timeout_add(GLib.PRIORITY_DEFAULT, ms, () => (act(), GLib.SOURCE_CONTINUE)));
    }

    _after(name, ms, act) {
        this._cancel(name);
        this.timers.set(name, GLib.timeout_add(GLib.PRIORITY_DEFAULT, ms, () => {
            this.timers.delete(name);
            act();
            return GLib.SOURCE_REMOVE;
        }));
    }

    _cancel(name) {
        if (this.timers.has(name))
            GLib.source_remove(this.timers.get(name));
        this.timers.delete(name);
    }

    destroy() {
        for (const name of [...this.timers.keys()])
            this._cancel(name);
        this.watcher?.force_exit();
        Main.sessionMode.disconnectObject(this);
        Main.layoutManager.disconnectObject(this);
        Main.panel.disconnectObject(this);
        Main.overview.disconnectObject(this);
        global.display.disconnectObject(this);
        Main.messageTray.translation_y = 0;
        if (this.redirects)
            global.compositor.enable_unredirect();
        this.held?.grab.dismiss();
        this.clockwork.stop();
        this.menu?.destroy();
        this.anchor?.destroy();
        Main.ctrlAltTabManager.removeGroup(this.isle);
        for (const a of [this.title, this.card, this.isle])
            a.remove_all_transitions();
        Main.layoutManager.removeChrome(this.isle);
        this.isle.destroy();
        this.space.destroy();
        this._restoreClock();
        St.ThemeContext.get_for_stage(global.stage).get_theme().unload_stylesheet(this.css);
    }
}
