"""Capture the real executable in an isolated profile; no fixture data is shipped.

Windows: python tools/competitive_capture.py target/release/rcl.exe
Linux:   python tools/competitive_capture.py target/.../rcl.exe --wine /path/to/wine
         (run under xvfb-run; use an isolated WINEPREFIX)
"""
from pathlib import Path
import argparse
import shutil
import subprocess
import tempfile

root = Path(__file__).resolve().parents[1]
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('exe', type=Path)
parser.add_argument('--wine')
parser.add_argument('--out', type=Path, default=root/'dist/competitive-captures')
parser.add_argument('--case', default='all')
parser.add_argument('--timeout', type=float, default=120, help='wall-clock limit per capture, allowing for software OpenGL')
args = parser.parse_args()
args.out.mkdir(parents=True, exist_ok=True)

# Each number is the selected row of the next menu, starting at zero.
cases = {
    'home': ([], True, (1920,1080), 'main'),
    'home-small': ([], True, (800,600), 'main'),
    'home-hover': ([], True, (1920,1080), 'main'),
    'account-click': ([], True, (1920,1080), 'plugin:modern-ui:profile'),
    'profile': ([1], True, (1920,1080), 'plugin:modern-ui:profile'),
    'settings': ([3], True, (1920,1080), 'mui_settings'),
    'display': ([3,1,0], True, (800,600), 'display'),
    'font-small': ([3,1,0], True, (800,600), 'display'),
    'help': ([4], True, (1280,800), 'plugin:modern-ui:help'),
    'cameras': ([3,1,1,6], True, (1280,800), 'plugin:modern-ui:cameras'),
    'walls': ([3,1,2,0], True, (1280,800), 'plugin:modern-ui:walls'),
    'hud-settings': ([3,1,1,7], True, (800,600), 'hud'),
    'browser': ([0,0], True, (1280,800), 'browser'),
    'leaderboard': ([2,0], True, (1920,1080), 'plugin:modern-ui:board_tst'),
    'practice': ([], False, (1920,1080), 'game'),
    'scoreboard': ([], False, (1280,800), 'game'),
    'skin-off': ([3,3,0], True, (1280,800), 'plugshow:modern-ui'),
}
selected = cases if args.case == 'all' else {name:cases[name] for name in args.case.split(',')}

def winpath(path):
    path = str(path.resolve())
    return 'Z:' + path.replace('/', '\\') if args.wine else path

with tempfile.TemporaryDirectory(prefix='competitive-capture-', dir=args.out) as scratch:
    profile=Path(scratch)
    shutil.copy2(args.exe, profile/'rcl.exe')
    shutil.copytree(root/'plugins/modern-ui', profile/'plugins/modern-ui')
    for name,(steps,menu,(width,height),screen) in selected.items():
        (profile/'user.cfg').write_text('RCL_PLUGINS_ON modern-ui\nKEYS_IMPORTED 1\nCAMERA_IMPORTED 1\nFULLSCREEN 0\nMAX_FPS 60\n')
        at,events=.4,[]
        for row in steps:
            for key in [40]*row+[13]:
                events += [f'{at:.3f} k{key}',f'{at+.025:.3f} n{key}']
                at += .12
            at += .15
        if name == 'scoreboard':
            events.append('3.0 d15')  # physical Tab: original scoreboard binding
        if name == 'home-hover':
            events.append(f'1.0 m{260 + (552 << 16)}')
        if name == 'account-click':
            events += [f'1.0 m{1824 + (70 << 16)}', '1.15 b513', '1.18 b514']
        if name in ('font-small','skin-off'):
            events += [f'{at:.3f} k13', f'{at+.025:.3f} n13']
            at += .15
        end=max(4.5,at+2)
        if name in ('browser','leaderboard'): end=12
        if name == 'scoreboard': end=7
        bitmap=args.out/(name+'.bmp')
        command=([args.wine] if args.wine else [])+[str((profile/'rcl.exe').resolve()),'--shot',winpath(bitmap),str(end),'--size',f'{width}x{height}']
        if menu: command += ['--menu']
        if events: command += ['--script',';'.join(events)]
        try:
            result=subprocess.run(command,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,timeout=args.timeout)
        except subprocess.TimeoutExpired as error:
            (args.out/(name+'.log')).write_bytes((error.stdout or b'') + b'\ncapture timed out\n')
            raise SystemExit(f'{name}: capture timed out; see {args.out/(name+".log")}') from None
        (args.out/(name+'.log')).write_bytes(result.stdout)
        if result.returncode or not bitmap.exists():
            raise SystemExit(f'{name}: capture failed; see {args.out/(name+".log")}')
        status=result.stdout.decode('utf-8', errors='replace').splitlines()
        expected=f'capture screen {screen} scores={str(name == "scoreboard").lower()}'
        plugin_ok = ('capture plugin modern-ui running' in status) if name != 'skin-off' else not any(line.startswith('capture plugin modern-ui ') for line in status)
        if expected not in status or not plugin_ok:
            raise SystemExit(f'{name}: wrong screen or stopped plugin; see {args.out/(name+".log")}')
        try:
            from PIL import Image
            Image.open(bitmap).save(args.out/(name+'.png'))
            bitmap.unlink()
        except ImportError:
            pass
        print(name, flush=True)
