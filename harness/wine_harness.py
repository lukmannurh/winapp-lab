#!/usr/bin/env python3
"""Reusable Wine test harness for Windows desktop apps on this VM.

One isolated prefix per app, Xvfb at a fixed resolution, screenshots,
counted PASS / FAIL / UNTESTABLE scenarios, and a report that separates
proven in Wine, substitute backend, dugaan, and needs real Windows.
"""
import hashlib, json, os, re, shutil, subprocess, tempfile, time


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
        if winver not in ('win10', 'win11'):
            raise ValueError('winver harus win10 atau win11')
        w, h = resolution
        if not (320 <= int(w) <= 7680 and 200 <= int(h) <= 4320):
            raise ValueError('resolusi di luar batas 320x200..7680x4320')
        if not re.fullmatch(r':\d+(\.\d+)?', str(display)):
            raise ValueError('display harus bentuk :99')
        self.winver = winver
        self.resolution = (int(w), int(h))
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
        num = self.display[1:].split('.')[0]
        sock = f'/tmp/.X11-unix/X{num}'
        if os.path.exists(sock):
            return True
        w, h = self.resolution
        self._xvfb = subprocess.Popen(
            ['Xvfb', self.display, '-screen', '0', f'{w}x{h}x24',
             '-nolisten', 'tcp'],
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        end = time.monotonic() + 5
        while time.monotonic() < end:
            if os.path.exists(sock):
                return True
            if self._xvfb.poll() is not None:
                return False
            time.sleep(0.02)
        return os.path.exists(sock)

    def init_prefix(self):
        """First boot, set Windows mode, drop the z: filesystem mapping."""
        self.ensure_xvfb()
        if not os.path.exists(os.path.join(self.prefix, 'system.reg')):
            r = subprocess.run([self.wine, 'wineboot', '--init'], env=self.env,
                               capture_output=True, timeout=180)
            self.kill_server()
            if r.returncode != 0:
                return False
        # Windows version: win10 or win11
        r = subprocess.run([self.wine, 'reg', 'add',
                        r'HKCU\Software\Wine', '/v', 'Version',
                        '/d', self.winver, '/f'],
                       env=self.env, capture_output=True, timeout=60)
        self.kill_server()
        if r.returncode != 0:
            return False
        # Security: remove z: -> / so the app cannot walk the whole disk.
        zlink = os.path.join(self.prefix, 'dosdevices', 'z:')
        if os.path.islink(zlink) or os.path.isfile(zlink):
            os.unlink(zlink)
        return os.path.exists(os.path.join(self.prefix, 'system.reg'))

    def kill_server(self):
        try:
            subprocess.run([self.wineserver, '-k'], env=self.env,
                           capture_output=True, timeout=30)
        except (OSError, subprocess.TimeoutExpired):
            pass

    # -- scenarios -------------------------------------------------------
    def record(self, group, name, status, detail='', evidence='wine'):
        if status not in ('PASS', 'FAIL', 'UNTESTABLE'):
            raise ValueError(f'status tidak dikenal: {status}')
        detail = str(detail)
        self.results.append(dict(group=group, name=name, status=status,
                                 detail=detail[:300], evidence=evidence))
        print(f'[{status}] {group} :: {name} :: {detail[:160]}', flush=True)

    def shot(self, name):
        # Basename only: a scenario name must not write outside shots/.
        safe = re.sub(r'[^A-Za-z0-9._-]+', '_',
                      os.path.basename(str(name))).strip('._') or 'shot'
        p = os.path.join(self.shots, safe + '.png')
        if os.path.lexists(p):
            os.unlink(p)  # stale shot must not pass as new evidence
        w, h = self.resolution
        subprocess.run(['ffmpeg', '-y', '-loglevel', 'error', '-f', 'x11grab',
                        '-video_size', f'{w}x{h}', '-i', self.display,
                        '-frames:v', '1', p], timeout=30,
                       capture_output=True)
        return p if os.path.exists(p) and os.path.getsize(p) > 2000 else None

    def run_cli(self, group, name, args, timeout=60, expect_exit=0):
        self.ensure_xvfb()
        try:
            # Output to a temp file, read only the tail: an app that
            # prints without limit must not fill RAM on a 1 GB machine.
            with tempfile.TemporaryFile() as sink:
                r = subprocess.run([self.wine, self.exe] + list(args),
                                   env=self.env, stdout=sink,
                                   stderr=subprocess.STDOUT, timeout=timeout)
                sink.seek(0, os.SEEK_END)
                sink.seek(max(0, sink.tell() - 65536))
                out = sink.read().decode('utf-8', 'replace')
            out = out.strip().replace('\n', ' | ')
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
        # DEVNULL, not PIPE: nobody drains a pipe here, and a chatty
        # GUI app would block on a full pipe buffer.
        p = subprocess.Popen([self.wine, self.exe] + list(args), env=self.env,
                             stdout=subprocess.DEVNULL,
                             stderr=subprocess.DEVNULL)
        time.sleep(max(0, min(float(wait), 120)))
        alive = p.poll() is None
        sp = self.shot(shotname or name.replace(' ', '_')) if alive else None
        self.kill_server()
        try:
            p.wait(timeout=15)
        except subprocess.TimeoutExpired:
            p.kill()
            p.wait(timeout=15)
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
        w, h = self.resolution
        if not (0 <= int(x) < w and 0 <= int(y) < h):
            self.record(group, name, 'FAIL', f'klik di luar layar {x},{y}')
            return False
        env = dict(os.environ, DISPLAY=self.display)
        r = subprocess.run(['xdotool', 'mousemove', str(int(x)), str(int(y)),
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
