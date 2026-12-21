#!/usr/bin/env python3
"""Started by the island. Reads (never writes) Claude Code's own files and reports every conversation
that is working as a task file, so the island shows Claude's activity without any agent doing anything.

~/.claude/sessions/<pid>.json          which conversations run, and whether they are busy
~/.config/Claude/claude-code-sessions  their titles
~/.claude/projects/*/<session>.jsonl   the latest step (only new lines are read)
"""
import glob, json, os, re, sys, threading, time

DIR = sys.argv[1]
HOME = os.path.expanduser('~')
DESKTOP = os.path.join(os.environ['APPDATA'], 'Claude') if os.name == 'nt' else f'{HOME}/.config/Claude'  # the desktop app's files
MARKS = {'✓': 'done', '✱': 'now', '○': 'todo'}

def load(path):
    try:
        with open(path) as f: return json.load(f)
    except (OSError, ValueError): return None

def alive(s):
    if os.name == 'nt':  # no /proc: ask Windows whether the process still runs
        import ctypes
        k = ctypes.windll.kernel32
        h = k.OpenProcess(0x1000, False, int(s.get('pid') or 0))
        if not h: return False
        code = ctypes.c_ulong(); ok = k.GetExitCodeProcess(h, ctypes.byref(code)); k.CloseHandle(h)
        return bool(ok) and code.value == 259
    try:
        with open(f"/proc/{s['pid']}/stat") as f: return f.read().rsplit(')', 1)[1].split()[19] == str(s.get('procStart'))
    except (OSError, IndexError, KeyError): return False

def base(p): return os.path.basename(str(p or '').rstrip('/')) or 'a file'

def describe(name, i):
    """(what Claude is doing in plain words, which animation fits)"""
    if name == 'Bash': return i.get('description') or 'Running a command', 'code'
    if name in ('Edit', 'Write', 'NotebookEdit'): return f"Editing {base(i.get('file_path') or i.get('notebook_path'))}", 'code'
    if name == 'Read': return f"Reading {base(i.get('file_path'))}", 'scan'
    if name in ('Grep', 'Glob', 'ToolSearch'): return 'Searching', 'scan'
    if name in ('WebSearch', 'WebFetch'): return 'Looking on the web', 'scan'
    if name in ('Agent', 'Task'): return i.get('description') or 'Working with a helper', 'dots'
    if name == 'Skill': return f"Using the {str(i.get('skill', '')).split(':')[-1]} skill", 'dots'
    if name == 'AskUserQuestion': return 'Has a question for you', 'dots'
    if 'rowser' in name or 'chrome' in name: return 'Using the browser', 'scan'
    if name.startswith('mcp__'): return name.split('__')[-1].replace('_', ' ').replace('-', ' ').capitalize(), 'dots'
    return name, 'dots'

def checklist(name, i):
    """Steps from a checklist tool, None if this is not one."""
    items = None
    if name.endswith('update_progress_checklist'):
        items = [{'text': m[2].strip(), 'state': MARKS[m[1]]} for m in re.finditer(r'^\s*([✓✱○])\s*(.+)$', str(i.get('text', '')), re.M)]
    elif name == 'TodoWrite':
        items = [{'text': t.get('content', ''), 'state': {'completed': 'done', 'in_progress': 'now'}.get(t.get('status'), 'todo')}
                 for t in i.get('todos') or [] if isinstance(t, dict)]
    if items is None: return None
    return {'done': sum(s['state'] == 'done' for s in items), 'total': len(items), 'items': items}

class Conversation:
    def __init__(self): self.path = None; self.at = 0; self.doing = ('Thinking', 'dots'); self.steps = None; self.title = None; self.title_time = 0

    def follow(self, sid):
        if not self.path:
            hits = glob.glob(f'{HOME}/.claude/projects/*/{glob.escape(sid)}.jsonl')
            if not hits: return
            self.path = hits[0]; self.at = max(0, os.path.getsize(self.path) - 6_000_000)
        try:
            with open(self.path, 'rb') as f:
                f.seek(self.at); data = f.read()
        except OSError: return
        end = data.rfind(b'\n') + 1; self.at += end
        for line in data[:end].splitlines():
            if b'"type":"assistant"' not in line: continue
            try: d = json.loads(line)
            except ValueError: continue
            if d.get('type') != 'assistant' or d.get('isSidechain'): continue
            for c in (d.get('message') or {}).get('content') or []:
                if not isinstance(c, dict): continue
                if c.get('type') == 'tool_use':
                    name, i = str(c.get('name', '')), c.get('input') or {}
                    steps = checklist(name, i)
                    if steps is not None: self.steps = steps
                    else: self.doing = describe(name, i)
                elif c.get('type') == 'thinking': self.doing = ('Thinking', 'dots')
                elif c.get('type') == 'text': self.doing = ('Writing an answer', 'dots')

    def name(self, s):
        if time.time() - self.title_time > 20:  # a big file, and titles rarely change
            self.title_time = time.time()
            for p in glob.glob(f"{DESKTOP}/claude-code-sessions/*/*/{glob.escape(str(s.get('hostSessionId')))}.json"):
                self.title = (load(p) or {}).get('title') or self.title
        return self.title or (s.get('name') if s.get('nameSource') != 'derived' else None) or f"Working in {base(s.get('cwd'))}"

def write(path, t):
    tmp = f'{path}.{os.getpid()}.tmp'
    with open(tmp, 'w') as f: json.dump(t, f)
    os.replace(tmp, path)

def watch_stdin(gone):
    """The island holds our stdin open; when it goes away, so do we. (A thread, since Windows can't select() on a pipe.)"""
    try:
        while sys.stdin.buffer.read(64): pass
    except (OSError, ValueError): pass
    gone.set()

def main():
    gone = threading.Event()
    threading.Thread(target=watch_stdin, args=(gone,), daemon=True).start()
    for f in glob.glob(f'{DIR}/claude-*.json'): os.remove(f)
    seen, shown = {}, {}
    while True:
        now, active = time.time(), set()
        for f in glob.glob(f'{HOME}/.claude/sessions/*.json'):
            s = load(f)
            if not s or not s.get('sessionId') or s.get('status', 'idle') == 'idle' or not alive(s): continue
            sid = s['sessionId']; c = seen.setdefault(sid, Conversation()); c.follow(sid)
            waiting = s['status'] != 'busy'
            left = c.steps and c.steps['done'] < c.steps['total']
            tid = f'claude-{sid[:8]}'; active.add(tid)
            t = {'id': tid, 'source': 'claude', 'session': sid, 'host': s.get('hostSessionId'), 'title': c.name(s),
                 'detail': (str(s.get('waitingFor') or '') or 'Waiting for your answer. Click to open.') if waiting else c.doing[0],
                 'state': 'action' if waiting else 'running', 'percent': None, 'eta_seconds': None,
                 'steps': c.steps if left else None, 'show': None if left else c.doing[1],
                 'started': (s.get('statusUpdatedAt') or now * 1000) / 1000}
            old = shown.get(tid)
            if old is None or {k: v for k, v in old.items() if k != 'updated'} != t:
                shown[tid] = {**t, 'updated': now}; write(f'{DIR}/{tid}.json', shown[tid])
        for tid, t in list(shown.items()):
            if tid in active: continue
            if t['state'] in ('running', 'action'):  # it just ended its turn
                t.update(state='done', updated=now, detail='Claude has answered. Click to read it.', steps=None)
                write(f'{DIR}/{tid}.json', t)
            elif now - t['updated'] > 9:
                try: os.remove(f'{DIR}/{tid}.json')
                except OSError: pass
                del shown[tid]
        if gone.wait(1): break
    for tid in shown:
        try: os.remove(f'{DIR}/{tid}.json')
        except OSError: pass

main()
