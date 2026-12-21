#!/usr/bin/env python3
"""A guided tour of the island with made-up tasks (about 2 minutes). Nothing real is copied or changed.
   demo.py [--fast]    --fast shortens the scenes and answers by itself, for testing"""
import json, math, os, subprocess, sys, time

TP = [sys.executable, os.path.join(os.path.dirname(os.path.realpath(__file__)), 'atoll.py')]
FAST = '--fast' in sys.argv
used = set(); turn = 0

def tp(cmd, tid=None, **o):
    if tid and cmd != 'pin': used.add(tid)
    args = [x for k, v in o.items() for x in (f'--{k}', v if isinstance(v, str) else json.dumps(v))]
    return subprocess.run(TP + [cmd] + ([tid] if tid else []) + args, capture_output=True, text=True).stdout.strip()

def clear():
    for t in list(used): tp('clear', t)
    used.clear(); tp('pin')

def ask(title, detail, *buttons, until=None, wait=300):
    for t in list(used): tp('clear', t)
    args = [x for b in buttons for x in ('--button', b)] + (['--until', until] if until else [])
    used.add('demo-ask')
    out = subprocess.run(TP + ['ask', 'demo-ask', '--title', title, '--detail', detail, '--timeout', '3' if FAST else str(wait)] + args,
                         capture_output=True, text=True).stdout.strip()
    if out in ('stop', 'cleared') or (out == 'timeout' and not FAST): raise KeyboardInterrupt
    return out

def scene(title, show=None, seconds=6, detail='', data=None, percent=True, steps=None, eta=None):
    seconds = 2 if FAST else seconds
    global turn
    before, turn = f'demo-{turn}', turn + 1
    me = f'demo-{turn}'; start = time.time(); first = True
    while (gone := time.time() - start) < seconds:
        u = gone / seconds; o = {'title': title, 'detail': detail or 'A made-up task. Keep the mouse here to see it larger.'}
        if show: o['show'] = show
        if percent: o['percent'] = round(5 + 90 * u, 1)
        if steps: o['steps'] = f'{min(steps, int(u * (steps + 1)))}/{steps}'
        if eta: o['eta'] = eta - gone
        if data: o['data'] = data(u) if callable(data) else data
        tp('set', me, **o)
        if first: tp('pin', me); tp('clear', before); used.discard(before); first = False
        time.sleep(0.4)

def main():
    ask('Island tour', 'Fake tasks will show every animation, then you try the controls.', 'go=Start', 'stop=Not now', wait=7200)
    speeds = [30 + 22 * math.sin(i / 3) + 9 * math.sin(i * 1.7) for i in range(80)]
    scene('Filling bar', 'bar')
    scene('Files flying', 'transfer', data={'from': 'Laptop', 'to': 'PHOTOS'})
    scene('Closing ring', 'ring')
    scene('Step by step', 'steps', percent=False, steps=6)
    scene('Live speed graph', 'graph', data=lambda u: {'values': [round(v) for v in speeds[int(u * 40):int(u * 40) + 30]], 'unit': 'MB/s'})
    scene('Rolling counter', 'counter', data=lambda u: {'value': int(1180 + 300 * u), 'unit': 'photos'}, percent=False)
    scene('Countdown', 'countdown', eta=15, percent=False)
    scene('Checking files', 'scan', percent=False)
    scene('Writing code', 'code', percent=False)
    scene('Thinking', 'dots', percent=False)
    scene('Unknown length', 'wave', percent=False)

    ask('Now you try', '1. Move the mouse onto the island: it grows a little.\n2. Stay on it: the details open.', 'next=OK', 'stop=Stop here')
    scene('Hover over me', 'transfer', 12, data={'from': 'Laptop', 'to': 'PHOTOS'}, detail='These are the details of a task. Move away and they fold up again.')

    ask('Several tasks at once', 'Right-click the island and choose which one it shows. You can change the icon there too.', 'next=OK', 'stop=Stop here')
    for i, (t, p) in enumerate([('Copying photos', 35), ('Checking the backup', 72), ('Making thumbnails', 18)]):
        tp('set', f'demo-many-{i}', title=t, percent=p, detail='A made-up task.', eta=600 - 100 * i); time.sleep(0.3)
    time.sleep(2 if FAST else 18)
    clear()

    ask('It can ask you things', 'When Claude needs you, it opens like this. Which one do you like?', 'atoll=The atoll', 'palm=The palm tree')
    flag = time.time() + (1 if FAST else 6)
    ask('It notices by itself', 'Some requests close alone once the step is done, such as plugging in a drive. This one closes in 6 seconds.', until=f'"{sys.executable}" -c "import sys, time; sys.exit(time.time() < {int(flag)})"')

    tp('set', 'demo-fail', title='A task that fails', percent=60); time.sleep(2)
    tp('fail', 'demo-fail', detail='Made-up problem: the drive was unplugged.'); time.sleep(2 if FAST else 6)
    clear()
    tp('set', 'demo-done', title='A task that works', percent=95); time.sleep(2)
    tp('done', 'demo-done', detail='That was the tour. The green dot means a task ended while you were away. Click the island to open Claude.')
    used.discard('demo-done')  # stays, so that the green dot can be seen

try: main()
except KeyboardInterrupt: clear()
