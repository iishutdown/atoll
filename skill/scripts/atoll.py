#!/usr/bin/env python3
"""Drive Atoll in the desktop's top bar.

  atoll.py set ID --title T [--percent N] [--detail TEXT] [--eta SECONDS]
                           [--steps DONE/TOTAL] [--show COMPONENT] [--data JSON]
  atoll.py done ID [--detail TEXT]
  atoll.py fail ID [--detail TEXT]
  atoll.py clear ID
  atoll.py list
  atoll.py components          what --show and play accept
  atoll.py play NAME           play an overlay animation once
  atoll.py pin [ID]            show this task (no ID: automatic)
  atoll.py reload              install the skill's extension files and load them live
  atoll.py icon [NAME|FILE]    the resting icon: a drawn one (atoll, palm), or your own PNG, SVG or JPEG
  atoll.py icon --choose       pick the picture in the desktop's file chooser
  atoll.py ask ID --title T --detail TEXT [--button key=Label ...] [--until SHELL_CONDITION] [--timeout SECONDS]

`ask` pops out what the user has to do. It blocks, then prints the key of the button
they clicked, or `auto` when the --until command succeeds, or `timeout` (exit 1).

No --percent on `set` means "working, amount unknown" (the bar slides).
Fields you leave out keep their last value, except percent, eta and steps.
"""
import argparse, json, os, re, secrets, shutil, subprocess, sys, time
HERE = os.path.dirname(os.path.realpath(__file__))
SESSION, HOST = os.environ.get('CLAUDE_CODE_SESSION_ID'), os.environ.get('CLAUDE_CODE_HOST_SESSION_ID')
WINDOWS = os.name == 'nt'  # Windows has its own island (bin/atoll-island.exe); the task files and commands are the same
if WINDOWS:
    DIR = os.path.join(os.environ.get('LOCALAPPDATA') or os.path.expanduser('~/AppData/Local'), 'atoll', 'run')
    ISLAND_EXE = os.path.join(HERE, '..', 'bin', 'atoll-island.exe')
else:
    DIR = os.path.join(os.environ.get('XDG_RUNTIME_DIR') or f'/run/user/{os.getuid()}', 'atoll')

def pid_alive(pid):
    import ctypes
    k = ctypes.windll.kernel32
    h = k.OpenProcess(0x1000, False, int(pid))  # PROCESS_QUERY_LIMITED_INFORMATION
    if not h: return False
    code = ctypes.c_ulong()
    ok = k.GetExitCodeProcess(h, ctypes.byref(code)); k.CloseHandle(h)
    return bool(ok) and code.value == 259  # STILL_ACTIVE

def extension_active():
    if WINDOWS:
        pid = status().get('pid')
        return bool(pid) and pid_alive(pid)
    r = subprocess.run(['gnome-extensions', 'info', 'atoll@iishutdown.github.io'], capture_output=True, text=True)
    return 'State: ACTIVE' in r.stdout

NOT_RUNNING = ('The island is not running. Start it: ' + (ISLAND_EXE if WINDOWS else
               'it loads at the next login; check: gnome-extensions info atoll@iishutdown.github.io'))

EXT = os.path.join(HERE, '..', 'extension', 'atoll@iishutdown.github.io')
INSTALLED = os.path.join(os.environ.get('XDG_DATA_HOME') or os.path.expanduser('~/.local/share'), 'gnome-shell/extensions/atoll@iishutdown.github.io')

def status():
    try: return json.load(open(os.path.join(DIR, '.island-status')))
    except (OSError, ValueError): return {}

def island_running():
    return extension_active() and 'loaded' in status()

def command(cmd, name=None):
    """Send a command to the island and return its next status report."""
    if not island_running(): sys.exit(NOT_RUNNING)
    before, nonce = status(), secrets.token_hex(8)
    write(os.path.join(DIR, '.command'), {'cmd': cmd, 'name': name, 'nonce': nonce})
    for _ in range(50):
        time.sleep(0.1)
        after = status()
        if after and after != before: return after
    sys.exit('The island did not answer within 5 seconds.' + ('' if WINDOWS else ' See: journalctl --user -b _COMM=gnome-shell | tail -50'))

def reload():
    if WINDOWS:  # the Windows island reads the skill's own files, so there is nothing to copy
        start_tray()
        if not wait_for_island(): sys.exit(NOT_RUNNING)
        s = command('reload')
        if not s.get('ok'): sys.exit(f"The island failed to load: {s.get('error')}")
        print('Loaded:', ', '.join(c['name'] for c in s['components']))
        if s.get('errors'): sys.exit('\n'.join(f'{k}: {v}' for k, v in s['errors'].items()))
        return
    shutil.copytree(EXT, INSTALLED, dirs_exist_ok=True, ignore=shutil.ignore_patterns('__pycache__'))
    for f in os.listdir(os.path.join(INSTALLED, 'components')):
        if not os.path.exists(os.path.join(EXT, 'components', f)): os.remove(os.path.join(INSTALLED, 'components', f))
    if not island_running(): return print('Installed. The island is not running yet, so this loads at the next login.')
    s = command('reload')
    if not s.get('ok'): sys.exit(f"The island failed to load: {s.get('error')}")
    print('Loaded:', ', '.join(c['name'] for c in s['components']))
    if s.get('errors'): sys.exit('\n'.join(f'{k}: {v}' for k, v in s['errors'].items()))

def components():
    for f in sorted(os.listdir(os.path.join(EXT, 'components'))):
        m = re.search(r"about: '((?:[^'\\]|\\.)*)'(?:.*?kind: '(\w+)')?", open(os.path.join(EXT, 'components', f)).read())
        print(f"{f[:-3]:<11}{(m and m[2]) or 'visual':<9}{m[1].replace(chr(92), '') if m else '(no about text)'}")

def start_tray():
    """The extension only loads at login; until then a tray item shows the bar (tray.py keeps one copy).
    On Windows: starts the island itself when it is not running (it keeps one copy)."""
    if WINDOWS:
        if not extension_active() and os.path.isfile(ISLAND_EXE):
            subprocess.Popen([ISLAND_EXE], creationflags=0x00000008 | 0x00000200, close_fds=True,  # detached, own group
                             stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        return
    if not extension_active():
        subprocess.Popen([sys.executable, os.path.join(HERE, 'tray.py')], start_new_session=True,
                         stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)

def wait_for_island(seconds=5):
    for _ in range(int(seconds * 10)):
        if island_running(): return True
        time.sleep(0.1)
    return False

def ask(a, path):
    buttons = [dict(zip(('key', 'label'), b.split('=', 1))) for b in a.button]
    if any('label' not in b for b in buttons): sys.exit('--button must look like key=Label')
    if not buttons and not a.until: sys.exit('ask needs a --button or an --until condition, or it can never end')
    now, nonce, answer = time.time(), secrets.token_hex(8), path[:-5] + '.answer'
    write(path, {'id': a.id, 'title': a.title or a.id, 'detail': a.detail or '', 'state': 'action', 'percent': 100,
                 'eta_seconds': None, 'started': now, 'updated': now, 'nonce': nonce, 'buttons': buttons,
                 'session': SESSION, 'host': HOST})
    clicked = []; nid = None; bus = None
    if WINDOWS:
        start_tray()
        if not wait_for_island(): sys.exit(NOT_RUNNING)
    elif not extension_active():  # until the next login: a normal desktop notification with the same buttons
        from gi.repository import Gio, GLib
        start_tray()
        bus = Gio.bus_get_sync(Gio.BusType.SESSION)
        N = ('org.freedesktop.Notifications', '/org/freedesktop/Notifications', 'org.freedesktop.Notifications')
        esc = GLib.markup_escape_text
        nid = bus.call_sync(*N, 'Notify', GLib.Variant('(susssasa{sv}i)', ('Task progress', 0, 'dialog-information', a.title or a.id, esc(a.detail or ''),
            [x for b in buttons for x in (b['key'], b['label'])], {'urgency': GLib.Variant('y', 2)}, 0)), None, 0, -1, None).unpack()[0]
        bus.signal_subscribe(N[0], N[2], 'ActionInvoked', N[1], None, 0, lambda *x: clicked.append(x[5][1]) if x[5][0] == nid else None)
    result = None; last = 0
    while result is None:
        if bus is not None:
            ctx = GLib.MainContext.default()
            while ctx.pending(): ctx.iteration(False)
        if clicked and clicked[0] in [b['key'] for b in buttons]: result = clicked[0]
        try:
            d = json.load(open(answer))
            if d.get('nonce') == nonce: result = d['key']
        except (OSError, ValueError): pass
        try: gone = json.load(open(path)).get('nonce') != nonce
        except (OSError, ValueError): gone = True
        if result is None and gone: result = 'cleared'
        if result is None and a.until and time.time() - last > 2:
            last = time.time()
            if subprocess.run(a.until, shell=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL).returncode == 0: result = 'auto'
        if result is None and a.timeout and time.time() - now > a.timeout: result = 'timeout'
        time.sleep(0.3)
    if nid is not None:
        try: bus.call_sync(*N, 'CloseNotification', GLib.Variant('(u)', (nid,)), None, 0, -1, None)
        except GLib.Error: pass
    for f in (answer, path if result != 'cleared' else None):
        if f and os.path.exists(f): os.remove(f)
    print(result, flush=True)
    sys.exit(1 if result in ('timeout', 'cleared') else 0)

def write(path, t):
    tmp = f'{path}.{os.getpid()}.tmp'
    with open(tmp, 'w') as f: json.dump(t, f)
    os.replace(tmp, path)

def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument('cmd', choices=['set', 'done', 'fail', 'clear', 'list', 'ask', 'components', 'play', 'pin', 'reload', 'icon'])
    p.add_argument('id', nargs='?')
    p.add_argument('--title'); p.add_argument('--percent', type=float); p.add_argument('--detail'); p.add_argument('--eta', type=float)
    p.add_argument('--button', action='append', default=[]); p.add_argument('--until'); p.add_argument('--timeout', type=float)
    p.add_argument('--steps'); p.add_argument('--show'); p.add_argument('--data'); p.add_argument('--choose', action='store_true')
    a = p.parse_args()
    if a.steps and not re.fullmatch(r'\d+/[1-9]\d*', a.steps): p.error('--steps must look like 2/6')
    try: data = json.loads(a.data) if a.data else None
    except ValueError as e: p.error(f'--data is not JSON: {e}')
    if a.show and not os.path.exists(os.path.join(EXT, 'components', a.show + '.js')): p.error(f'no component "{a.show}"; see: atoll.py components')
    if a.detail: a.detail = a.detail.replace('\\n', '\n')  # shells pass a literal backslash-n
    os.makedirs(DIR, exist_ok=True)
    if a.cmd == 'list':
        for f in sorted(os.listdir(DIR)):
            if f.endswith('.json'): print(open(os.path.join(DIR, f)).read())
        return
    if a.cmd == 'components': return components()
    if a.cmd == 'reload': return reload()
    if a.cmd == 'icon':  # the extension's own helper, so the island's menu and this command do the same
        sys.exit(subprocess.run([sys.executable, os.path.join(EXT, 'pick_icon.py')] + (['--choose'] if a.choose else [a.id] if a.id else [])).returncode)
    if a.cmd == 'pin': return write(os.path.join(DIR, '.command'), {'cmd': 'pin', 'name': a.id, 'nonce': secrets.token_hex(8)})
    if a.cmd == 'play':
        if not command('play', a.id).get('played'): sys.exit(f'"{a.id}" is not an overlay; see: atoll.py components')
        return
    if not a.id or not re.fullmatch(r'[A-Za-z0-9._-]+', a.id): p.error('ID needed: letters, digits, dot, dash, underscore')
    path = os.path.join(DIR, a.id + '.json')
    if a.cmd == 'clear':
        if os.path.exists(path): os.remove(path)
        return
    if a.cmd == 'ask': return ask(a, path)
    try: t = json.load(open(path))
    except (OSError, ValueError): t = None
    now = time.time()
    if t is None or (a.cmd == 'set' and t['state'] != 'running'):
        t = {'id': a.id, 'title': (t or {}).get('title', a.id), 'detail': '', 'started': now}
    t['state'] = {'set': 'running', 'done': 'done', 'fail': 'failed'}[a.cmd]
    if a.title: t['title'] = a.title
    if a.detail is not None: t['detail'] = a.detail
    t['percent'] = None if a.percent is None else max(0.0, min(100.0, a.percent))
    t['eta_seconds'] = a.eta
    t['steps'] = dict(zip(('done', 'total'), map(int, a.steps.split('/')))) if a.steps else None
    if a.show: t['show'] = a.show
    if data is not None: t['data'] = data
    t.update(updated=now, session=SESSION, host=HOST)
    write(path, t)
    start_tray()

main()
