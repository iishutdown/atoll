#!/usr/bin/env python3
"""Stand-in for the GNOME extension until the next login: a tray item with a text bar.
Click it for the details (tray items cannot show anything on hover in GNOME)."""
import fcntl, json, os, subprocess, sys, time
from gi.repository import Gio, GLib
DIR = os.path.join(os.environ.get('XDG_RUNTIME_DIR') or f'/run/user/{os.getuid()}', 'atoll')
os.makedirs(DIR, exist_ok=True)
lock = open(os.path.join(DIR, 'tray.lock'), 'w')
try: fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
except OSError: sys.exit(0)
V = GLib.Variant; W = 12; pulse = 0

def tasks():
    out = []
    for f in os.listdir(DIR):
        if not f.endswith('.json'): continue
        try: t = json.load(open(os.path.join(DIR, f)))
        except (OSError, ValueError): continue
        if t['state'] in ('running', 'action') or time.time() - t['updated'] < 900: out.append(t)
    return sorted(out, key=lambda t: (['action', 'running', 'failed', 'done'].index(t['state']), t['started']))

def mins(s): return 'under a minute' if s < 60 else f'{round(s/60)} min' if s < 3600 else f'{int(s//3600)} h {round(s%3600/60)} min'
def short(t): return {'action': 'your turn', 'done': 'done ✓', 'failed': 'stopped !'}.get(t['state']) or ('' if t['percent'] is None else f"{int(t['percent'])}%")
def label(ts):
    global pulse
    if not ts: return ''
    t = ts[0]
    if t['state'] == 'running' and t['percent'] is None:
        pulse = (pulse + 1) % W; b = ''.join('▰' if (i - pulse) % W < 3 else '▱' for i in range(W))
    else:
        n = int(W * (t['percent'] if t['state'] == 'running' else 100) / 100); b = '▰' * n + '▱' * (W - n)
    return f'{b} {short(t)}' + (f'  +{len(ts)-1}' if len(ts) > 1 else '')
def rows(ts):
    out = []; now = time.time()
    for t in ts:
        out.append(f"{t['title']}  {short(t)}"); out += (t['detail'] or '').split('\n') if t['detail'] else []
        if t['state'] == 'running':
            s = f"Running for {mins(now - t['started'])}"
            if t.get('eta_seconds'): s += f", about {mins(max(0, t['eta_seconds'] - (now - t['updated'])))} left"
            out.append(s)
            if now - t['updated'] > 300: out.append(f"No update for {mins(now - t['updated'])}, it may have stopped")
    return out

SNI = '''<node><interface name="org.kde.StatusNotifierItem">''' + ''.join(f'<property name="{n}" type="{t}" access="read"/>' for n, t in
    [('Category','s'),('Id','s'),('Title','s'),('Status','s'),('IconName','s'),('Menu','o'),('ItemIsMenu','b'),('XAyatanaLabel','s'),('XAyatanaLabelGuide','s')]) + '''
<signal name="XAyatanaNewLabel"><arg type="s"/><arg type="s"/></signal></interface></node>'''
MENU = '''<node><interface name="com.canonical.dbusmenu">
<property name="Version" type="u" access="read"/><property name="TextDirection" type="s" access="read"/><property name="Status" type="s" access="read"/><property name="IconThemePath" type="as" access="read"/>
<method name="GetLayout"><arg type="i" direction="in"/><arg type="i" direction="in"/><arg type="as" direction="in"/><arg type="u" direction="out"/><arg type="(ia{sv}av)" direction="out"/></method>
<method name="GetGroupProperties"><arg type="ai" direction="in"/><arg type="as" direction="in"/><arg type="a(ia{sv})" direction="out"/></method>
<method name="GetProperty"><arg type="i" direction="in"/><arg type="s" direction="in"/><arg type="v" direction="out"/></method>
<method name="Event"><arg type="i" direction="in"/><arg type="s" direction="in"/><arg type="v" direction="in"/><arg type="u" direction="in"/></method>
<method name="AboutToShow"><arg type="i" direction="in"/><arg type="b" direction="out"/></method>
<signal name="LayoutUpdated"><arg type="u"/><arg type="i"/></signal>
<signal name="ItemsPropertiesUpdated"><arg type="a(ia{sv})"/><arg type="a(ias)"/></signal></interface></node>'''
cur = {'label': '', 'rows': [], 'rev': 1}
props = lambda i: {'label': V('s', cur['rows'][i-1].replace('_', '__')), 'enabled': V('b', True)} if 0 < i <= len(cur['rows']) else {'children-display': V('s', 'submenu')}
def menu_call(c, s, p, i, m, args, inv):
    if m == 'GetLayout':
        kids = [V('(ia{sv}av)', (n, props(n), [])) for n in range(1, len(cur['rows']) + 1)] if args[0] == 0 else []
        inv.return_value(V('(u(ia{sv}av))', (cur['rev'], (args[0], props(args[0]), kids))))
    elif m == 'GetGroupProperties':
        ids = args[0] or range(0, len(cur['rows']) + 1); inv.return_value(V('(a(ia{sv}))', ([(n, props(n)) for n in ids],)))
    elif m == 'GetProperty': inv.return_value(V('(v)', (props(args[0]).get(args[1], V('s', '')),)))
    elif m == 'AboutToShow': inv.return_value(V('(b)', (False,)))
    else: inv.return_value(None)
P = {'Category': V('s','ApplicationStatus'), 'Id': V('s','atoll'), 'Title': V('s','Task progress'), 'Status': V('s','Active'), 'IconName': V('s','emblem-synchronizing-symbolic'),
     'Menu': V('o','/Menu'), 'ItemIsMenu': V('b', True), 'XAyatanaLabelGuide': V('s', '▰'*W + ' 100%')}
MP = {'Version': V('u', 3), 'TextDirection': V('s','ltr'), 'Status': V('s','normal'), 'IconThemePath': V('as', [])}
bus = Gio.bus_get_sync(Gio.BusType.SESSION); info = lambda x: Gio.DBusNodeInfo.new_for_xml(x).interfaces[0]
bus.register_object('/StatusNotifierItem', info(SNI), None, lambda c,s,p,i,n: V('s', cur['label']) if n == 'XAyatanaLabel' else P[n], None)
bus.register_object('/Menu', info(MENU), menu_call, lambda c,s,p,i,n: MP[n], None)
loop = GLib.MainLoop(); n = 0
def tick():
    global n
    ts = tasks(); n += 1
    if not ts: loop.quit(); return False
    if n % 15 == 0 and 'State: ACTIVE' in subprocess.run(['gnome-extensions','info','atoll@iishutdown.github.io'], capture_output=True, text=True).stdout: loop.quit(); return False
    l, r = label(ts), rows(ts)
    if l != cur['label']: cur['label'] = l; bus.emit_signal(None, '/StatusNotifierItem', 'org.kde.StatusNotifierItem', 'XAyatanaNewLabel', V('(ss)', (l, '▰'*W + ' 100%')))
    if r != cur['rows']: cur['rows'] = r; cur['rev'] += 1; bus.emit_signal(None, '/Menu', 'com.canonical.dbusmenu', 'LayoutUpdated', V('(ui)', (cur['rev'], 0)))
    return True
if tick():
    bus.call_sync('org.kde.StatusNotifierWatcher', '/StatusNotifierWatcher', 'org.kde.StatusNotifierWatcher', 'RegisterStatusNotifierItem', V('(s)', (bus.get_unique_name(),)), None, 0, -1, None)
    GLib.timeout_add_seconds(2, tick); loop.run()
