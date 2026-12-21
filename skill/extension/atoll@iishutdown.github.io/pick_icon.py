#!/usr/bin/env python3
"""Choose the island's icon: one of the drawn ones, or a picture file of your own.

  pick_icon.py                 show the current icon and the choices
  pick_icon.py FILE            use this picture (PNG, SVG or JPEG; Atoll keeps its own copy)
  pick_icon.py --choose        pick the picture in the desktop's file chooser
  pick_icon.py NAME            go back to a drawn icon, such as atoll or palm

A picture is shown 20 pixels high and breathes gently while a task runs.
An SVG whose name ends in -symbolic.svg is coloured like the island (amber when it is your turn).
The island's right-click menu calls this with --choose; atoll.py calls it for `atoll.py icon`.
"""
import hashlib, json, os, re, secrets, shutil, sys

HERE = os.path.dirname(os.path.realpath(__file__))
if os.name == 'nt':  # the same places as the Windows island (windows/src/paths.rs)
    LOCAL = os.path.join(os.environ.get('LOCALAPPDATA') or os.path.expanduser('~/AppData/Local'), 'atoll')
    CONFIG = os.path.join(os.environ.get('APPDATA') or os.path.expanduser('~/AppData/Roaming'), 'atoll', 'atoll.json')
    ICONS, RUNTIME = os.path.join(LOCAL, 'icons'), os.path.join(LOCAL, 'run')
else:
    CONFIG = os.path.join(os.environ.get('XDG_CONFIG_HOME') or os.path.expanduser('~/.config'), 'atoll.json')
    ICONS = os.path.join(os.environ.get('XDG_DATA_HOME') or os.path.expanduser('~/.local/share'), 'atoll', 'icons')
    RUNTIME = os.path.join(os.environ.get('XDG_RUNTIME_DIR') or f'/run/user/{os.getuid()}', 'atoll')
KINDS = {'.png': 'image/png', '.svg': 'image/svg+xml', '.jpg': 'image/jpeg', '.jpeg': 'image/jpeg'}
MAX_BYTES = 4 * 1024 * 1024


def settings():
    try:
        with open(CONFIG) as f:
            s = json.load(f)
        return s if isinstance(s, dict) else {}
    except (OSError, ValueError):
        return {}


def write_json(path, data):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    tmp = f'{path}.{os.getpid()}.tmp'
    with open(tmp, 'w') as f:
        json.dump(data, f)
    os.replace(tmp, path)


def tell_island():
    """The island re-reads the settings at once; without it running, they apply at its next start."""
    if os.path.isdir(RUNTIME):
        write_json(os.path.join(RUNTIME, '.command'), {'cmd': 'icon', 'nonce': secrets.token_hex(8)})


def drawn_icons():
    names = []
    for f in sorted(os.listdir(os.path.join(HERE, 'components'))):
        if f.endswith('.js') and re.search(r"kind:\s*'icon'", open(os.path.join(HERE, 'components', f)).read()):
            names.append(f[:-3])
    return names


def check_picture(path):
    """Returns an error to show, or None. Refuses what the top bar could not show."""
    ext = os.path.splitext(path)[1].lower()
    if ext not in KINDS:
        return f'{os.path.basename(path)}: use a PNG, SVG or JPEG file'
    if not os.path.isfile(path):
        return f'{path}: no such file'
    if os.path.getsize(path) > MAX_BYTES:
        return f'{os.path.basename(path)} is over 4 MB; a 20-pixel icon needs much less'
    try:
        import gi
        gi.require_version('GdkPixbuf', '2.0')
        from gi.repository import GdkPixbuf, GLib
    except (ImportError, ValueError):
        return None  # can't check here; the island shows a "missing picture" sign if it can't read it
    try:
        GdkPixbuf.Pixbuf.new_from_file_at_size(path, 20, 20)
    except GLib.Error as e:
        return f'{os.path.basename(path)} could not be read as a picture: {e.message}'
    return None


def use_picture(path):
    path = os.path.abspath(os.path.expanduser(path))
    err = check_picture(path)
    if err:
        sys.exit(err)
    with open(path, 'rb') as f:
        digest = hashlib.sha256(f.read()).hexdigest()[:12]
    ext = os.path.splitext(path)[1].lower()
    # A new name for new content, so the shell does not show a cached older picture.
    name = digest + ('-symbolic.svg' if path.lower().endswith('-symbolic.svg') else ext)
    os.makedirs(ICONS, exist_ok=True)
    dest = os.path.join(ICONS, name)
    if dest != path:
        shutil.copyfile(path, dest)
    for old in os.listdir(ICONS):
        if old != name:
            os.remove(os.path.join(ICONS, old))
    s = settings()
    s.update(icon='file', icon_file=dest)
    write_json(CONFIG, s)
    tell_island()
    print(f'Icon: {os.path.basename(path)} (copied to {dest})')


def use_drawn(name):
    if name not in drawn_icons():
        sys.exit(f'No icon "{name}". Drawn icons: {", ".join(drawn_icons())}; or give a picture file.')
    s = settings()
    s['icon'] = name
    write_json(CONFIG, s)
    tell_island()
    print(f'Icon: {name}')


def choose():
    """Asks through the desktop portal, which shows the normal GNOME file chooser (on Windows, Windows' own)."""
    if os.name == 'nt':
        try:
            import tkinter, tkinter.filedialog
        except ImportError:
            sys.exit('Python has no file chooser here. Give the file instead: pick_icon.py FILE, or right-click the island.')
        root = tkinter.Tk(); root.withdraw()
        path = tkinter.filedialog.askopenfilename(title='Choose a picture for the island', filetypes=[('Pictures', '*.png *.svg *.jpg *.jpeg')])
        root.destroy()
        return use_picture(path) if path else print('No picture chosen; the icon is unchanged.')
    from gi.repository import Gio, GLib
    bus = Gio.bus_get_sync(Gio.BusType.SESSION)
    token = 'atoll' + secrets.token_hex(6)
    handle = f"/org/freedesktop/portal/desktop/request/{bus.get_unique_name()[1:].replace('.', '_')}/{token}"
    loop, picked = GLib.MainLoop(), []

    def answered(_bus, _sender, _path, _iface, _signal, params):
        code, results = params.unpack()
        if code == 0:
            picked.extend(results.get('uris', []))
        loop.quit()

    # Subscribe before asking, so that a quick answer is not missed.
    bus.signal_subscribe('org.freedesktop.portal.Desktop', 'org.freedesktop.portal.Request', 'Response',
                         handle, None, Gio.DBusSignalFlags.NONE, answered)
    pictures = ('Pictures', [(1, m) for m in sorted(set(KINDS.values()))])
    options = {
        'handle_token': GLib.Variant('s', token),
        'modal': GLib.Variant('b', True),
        'filters': GLib.Variant('a(sa(us))', [pictures]),
        'current_filter': GLib.Variant('(sa(us))', pictures),
    }
    try:
        bus.call_sync('org.freedesktop.portal.Desktop', '/org/freedesktop/portal/desktop', 'org.freedesktop.portal.FileChooser',
                      'OpenFile', GLib.Variant('(ssa{sv})', ('', 'Choose a picture for the island', options)),
                      None, Gio.DBusCallFlags.NONE, -1, None)
    except GLib.Error as e:
        sys.exit(f'The file chooser could not open: {e.message}\nGive the file instead: pick_icon.py FILE')
    loop.run()
    if not picked:
        return print('No picture chosen; the icon is unchanged.')
    path = Gio.File.new_for_uri(picked[0]).get_path()
    if not path:
        sys.exit(f'Atoll can only use a local file, not {picked[0]}')
    use_picture(path)


def main():
    args = sys.argv[1:]
    if args and args[0] in ('-h', '--help'):
        return print(__doc__.strip())
    if not args:
        s = settings()
        now = s.get('icon', 'atoll')
        print(f"Icon: {'your picture, ' + s.get('icon_file', '?') if now == 'file' else now}")
        print(f"Drawn icons: {', '.join(drawn_icons())}. Or a picture: pick_icon.py FILE, or --choose.")
        return
    if args[0] == '--choose':
        return choose()
    target = args[0]
    if os.path.splitext(target)[1] or os.sep in target:
        return use_picture(target)
    if target == 'file' and settings().get('icon_file'):  # back to the picture chosen before
        return use_picture(settings()['icon_file'])
    use_drawn(target)


if __name__ == '__main__':
    main()
