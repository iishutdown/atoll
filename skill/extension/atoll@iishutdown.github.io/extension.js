// Loader only. Everything visible lives in island.js, lib.js, island.css and components/, which are
// imported fresh on `atoll.py reload`, so they can change without logging out.
// This file is the one that GNOME caches until the next login: keep it small.
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';

const DIR = GLib.build_filenamev([GLib.get_user_runtime_dir(), 'atoll']);

export default class AtollExtension extends Extension {
    enable() {
        this._on = true;
        GLib.mkdir_with_parents(DIR, 0o700);
        this._load();
        this._monitor = Gio.File.new_for_path(DIR).monitor_directory(Gio.FileMonitorFlags.WATCH_MOVES, null);
        this._monitor.connect('changed', (_m, file, other) => {
            if (file.get_basename() === '.command' || other?.get_basename() === '.command')
                this._command();
            else
                this._island?.changed();
        });
    }

    disable() {
        this._on = false;
        this._monitor.cancel();
        this._monitor = null;
        this._unload();
    }

    async _load() {
        const v = this._version = `${GLib.get_monotonic_time()}`;
        try {
            const {Island} = await import(`file://${this.path}/island.js?v=${v}`);
            const island = await Island.create(this, DIR, v);
            if (this._on && this._version === v)
                this._island = island;
            else
                island.destroy();
        } catch (e) {
            logError(e, 'Atoll');
            this.report({ok: false, error: `${e}\n${e.stack ?? ''}`});
        }
    }

    _unload() {
        this._version = null;
        this._island?.destroy();
        this._island = null;
    }

    report(status) {
        GLib.file_set_contents(`${DIR}/.island-status`, JSON.stringify({loaded: this._version, ...status}));
    }

    _command() {
        let c;
        try {
            c = JSON.parse(new TextDecoder().decode(GLib.file_get_contents(`${DIR}/.command`)[1]));
        } catch {
            return;
        }
        if (c.nonce === this._nonce)
            return;
        this._nonce = c.nonce;
        if (c.cmd === 'reload') {
            this._unload();
            this._load();
        } else {
            this._island?.command(c);
        }
    }
}
