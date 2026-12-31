#!/usr/bin/env python3
"""Reusable Wine test harness for Windows desktop apps on this VM.

One isolated prefix per app, Xvfb at a fixed resolution, screenshots,
counted PASS / FAIL / UNTESTABLE scenarios, and a report that separates
proven in Wine, substitute backend, dugaan, and needs real Windows.
"""
import hashlib, json, os, shutil, subprocess, time


def sha256(path):
    h = hashlib.sha256()
    with open(path, 'rb') as f:
        for chunk in iter(lambda: f.read(1 << 20), b''):
            h.update(chunk)
    return h.hexdigest()


class WineAppTest:
    def __init__(self, root, exe, wine_dir, winver='win10',
                 resolution=(1366, 768), display=':99'):
        self.root = os.path.expanduser(root)
        self.exe = os.path.expanduser(exe)
        self.wine_dir = os.path.expanduser(wine_dir)
        self.wine = os.path.join(self.wine_dir, 'bin', 'wine')
        self.wineserver = os.path.join(self.wine_dir, 'bin', 'wineserver')
        self.winver = winver
        self.resolution = resolution
        self.display = display
        self.prefix = os.path.join(self.root, 'prefix')
        self.shots = os.path.join(self.root, 'shots')
        self.results = []
        os.makedirs(self.shots, exist_ok=True)
        self.env = dict(os.environ,
                        WINEPREFIX=self.prefix, WINEARCH='win64',
                        DISPLAY=display,
                        WINEDLLOVERRIDES='mscoree,mshtml=',
                        WINEDEBUG='-all', LIBGL_ALWAYS_SOFTWARE='1')
        self._xvfb = None

    # -- environment -----------------------------------------------------
    def ensure_xvfb(self):
        r = subprocess.run(['pgrep', '-f', f'Xvfb {self.display}'],
                           capture_output=True)
        if r.returncode == 0:
            return True
        w, h = self.resolution
        self._xvfb = subprocess.Popen(
            ['Xvfb', self.display, '-screen', '0', f'{w}x{h}x24'],
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        time.sleep(2)
        return self._xvfb.poll() is None

    def init_prefix(self):
        """First boot, set Windows mode, drop the z: filesystem mapping."""
        self.ensure_xvfb()
        if not os.path.exists(os.path.join(self.prefix, 'system.reg')):
            subprocess.run([self.wine, 'wineboot', '--init'], env=self.env,
                           capture_output=True, timeout=180)
            self.kill_server()
        # Windows version: win10 or win11
        subprocess.run([self.wine, 'reg', 'add',
                        r'HKCU\Software\Wine', '/v', 'Version',
                        '/d', self.winver, '/f'],
                       env=self.env, capture_output=True, timeout=60)
        self.kill_server()
        # Security: remove z: -> / so the app cannot walk the whole disk.
        zlink = os.path.join(self.prefix, 'dosdevices', 'z:')
        if os.path.islink(zlink):
            os.unlink(zlink)
        return os.path.exists(os.path.join(self.prefix, 'system.reg'))

    def kill_server(self):
        subprocess.run([self.wineserver, '-k'], env=self.env,
                       capture_output=True, timeout=30)

    # -- scenarios -------------------------------------------------------
    def record(self, group, name, status, detail='', evidence='wine'):
        assert status in ('PASS', 'FAIL', 'UNTESTABLE')
        self.results.append(dict(group=group, name=name, status=status,
                                 detail=detail[:300], evidence=evidence))
        print(f'[{status}] {group} :: {name} :: {detail[:160]}', flush=True)

    def shot(self, name):
        p = os.path.join(self.shots, name + '.png')
        w, h = self.resolution
        subprocess.run(['ffmpeg', '-y', '-loglevel', 'error', '-f', 'x11grab',
                        '-video_size', f'{w}x{h}', '-i', self.display,
                        '-frames:v', '1', p], timeout=30,
                       capture_output=True)
        return p if os.path.exists(p) and os.path.getsize(p) > 2000 else None

    def run_cli(self, group, name, args, timeout=60, expect_exit=0):
        self.ensure_xvfb()
        try:
            r = subprocess.run([self.wine, self.exe] + args, env=self.env,
                               capture_output=True, text=True, timeout=timeout)
            out = (r.stdout + r.stderr).strip().replace('\n', ' | ')
            self.record(group, name,
                        'PASS' if r.returncode == expect_exit else 'FAIL',
                        f'exit={r.returncode} {out}')
            return r
        except subprocess.TimeoutExpired:
            self.record(group, name, 'FAIL', f'timeout {timeout}s')
        except Exception as e:
            self.record(group, name, 'FAIL', str(e))
        finally:
            self.kill_server()

    def run_gui(self, group, name, args, wait=6, shotname=None):
        """Launch a GUI mode, screenshot it, check the process lives.

        A live process is not proof the feature works. Read the screenshot.
        An error dialog means FAIL for that feature.
        """
        self.ensure_xvfb()
        p = subprocess.Popen([self.wine, self.exe] + args, env=self.env,
                             stdout=subprocess.PIPE,
                             stderr=subprocess.STDOUT, text=True)
        time.sleep(wait)
        alive = p.poll() is None
        sp = self.shot(shotname or name.replace(' ', '_')) if alive else None
        self.kill_server()
        try:
            p.wait(timeout=15)
        except subprocess.TimeoutExpired:
            p.kill()
        self.record(group, name, 'PASS' if (alive or p.returncode == 0)
                    else 'FAIL',
                    f'alive={alive} exit={p.returncode} shot={bool(sp)}')
        return alive, sp

    def click(self, group, name, x, y):
        """Click via xdotool. Without xdotool this is UNTESTABLE, not faked."""
        if not shutil.which('xdotool'):
            self.record(group, name, 'UNTESTABLE',
                        'xdotool tidak terpasang di mesin ini')
            return False
        env = dict(os.environ, DISPLAY=self.display)
        r = subprocess.run(['xdotool', 'mousemove', str(x), str(y),
                            'click', '1'], env=env, capture_output=True,
                           timeout=15)
        self.record(group, name, 'PASS' if r.returncode == 0 else 'FAIL',
                    f'klik {x},{y}')
        return r.returncode == 0

    def type_text(self, group, name, text):
        if not shutil.which('xdotool'):
            self.record(group, name, 'UNTESTABLE',
                        'xdotool tidak terpasang di mesin ini')
            return False
        env = dict(os.environ, DISPLAY=self.display)
        r = subprocess.run(['xdotool', 'type', '--', text], env=env,
                           capture_output=True, timeout=15)
        self.record(group, name, 'PASS' if r.returncode == 0 else 'FAIL',
                    f'ketik {len(text)} karakter')
        return r.returncode == 0

    # -- results ---------------------------------------------------------
    def summary(self):
        counts = {s: sum(1 for r in self.results if r['status'] == s)
                  for s in ('PASS', 'FAIL', 'UNTESTABLE')}
        counts['total'] = len(self.results)
        return counts

    def write_results(self):
        p = os.path.join(self.root, 'results.json')
        with open(p, 'w') as f:
            json.dump(dict(exe=self.exe, exe_sha256=sha256(self.exe),
                           winver=self.winver, summary=self.summary(),
                           results=self.results), f, indent=1)
        return p

    def write_report(self, title='Uji aplikasi Windows di Wine'):
        c = self.summary()
        lines = [f'# {title}', '',
                 f'Berkas diuji: `{self.exe}`',
                 f'SHA-256: `{sha256(self.exe)}`',
                 f'Mode Windows: {self.winver}. Resolusi: '
                 f'{self.resolution[0]}x{self.resolution[1]}.', '',
                 f"Total skenario: {c['total']}. Lulus {c['PASS']}. "
                 f"Gagal {c['FAIL']}. Tidak bisa diuji {c['UNTESTABLE']}.",
                 '', '## Skenario', '']
        for r in self.results:
            lines.append(f"- [{r['status']}] {r['group']} :: {r['name']} "
                         f"({r['evidence']}) {r['detail']}")
        lines += ['', '## Batas bukti', '',
                  'Hasil ini membuktikan perilaku di Wine saja. '
                  'Backend pengganti membuktikan alur, bukan encoder '
                  'Windows asli. Encoder Media Foundation, WASAPI, hotkey '
                  'global, DPI, multi-monitor, driver kernel, dan anti-cheat '
                  'tetap butuh Windows asli.', '']
        p = os.path.join(self.root, 'LAPORAN.md')
        with open(p, 'w') as f:
            f.write('\n'.join(lines))
        self.write_results()
        return p
