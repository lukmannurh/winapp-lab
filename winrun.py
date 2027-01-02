#!/usr/bin/env -S python3 -S
"""Single entry point for WinRun Lab.

Commands:
  winrun setup [args]      one-command setup: system tools, pinned Wine,
                           isolated prefix, doctor (see setup.py)
  winrun doctor [--json]   check package, tools, hardware, services
  winrun run <exe> [args]  run a Windows app in the test prefix
  winrun services audio    start PipeWire virtual speaker and microphone
  winrun services display  start Xvfb, or Xorg dummy dual display with --dual
  winrun probe [--json]    light capability matrix, starts no service
  winrun capture <out.mp4> [seconds]
  winrun vcapture [--frames N] [--fps N] [--out frames.jsonl]
                           record the virtual display from the Linux side
                           with FFmpeg x11grab (fallback, not DXGI or WGC)
  winrun stop              stop the Wine server for this prefix

Wine is not Windows. Results prove Wine and substitute services only.
"""
import os, re, signal, stat, sys, time
# json, shutil, and subprocess are imported only where needed:
# importing json alone costs about 20 ms and the full set took the
# launcher to about 77 ms (measured 1 Jan 2027). The shebang -S
# flag skips site-packages, which this launcher never uses.

ROOT = os.path.dirname(os.path.abspath(__file__))

def load_cfg():
    # The config is a flat file this project ships. Reading the known
    # keys with a regex avoids the json import on every run; any
    # config the regex cannot read falls back to the json module.
    with open(os.path.join(ROOT, 'config', 'default.json')) as f:
        text = f.read()
    cfg = dict(re.findall(r'"(\w+)":\s*"([^"]*)"', text))
    m = re.search(r'"resolution":\s*\[(\d+),\s*(\d+)\]', text)
    if m:
        cfg['resolution'] = [int(m.group(1)), int(m.group(2))]
    need = ('display', 'dll_overrides', 'prefix', 'proxy_bridge',
            'proxy_local', 'resolution', 'vulkan_icd', 'wine',
            'wineserver')
    if any(k not in cfg for k in need):
        import json
        cfg = json.loads(text)
    return cfg

CFG = load_cfg()
WINE = os.path.join(ROOT, CFG['wine'])
WINESERVER = os.path.join(ROOT, CFG['wineserver'])
PREFIX = os.path.join(ROOT, CFG['prefix'])
DISPLAY = CFG['display']
def private_dir(path, uid):
    """True when path is a real directory owned by uid with mode 0700."""
    try:
        st = os.lstat(path)
    except OSError:
        return False
    return (stat.S_ISDIR(st.st_mode) and st.st_uid == uid
            and st.st_mode & 0o077 == 0)

def runtime_dir():
    """Private runtime directory for sockets and markers.

    Use the caller's XDG_RUNTIME_DIR when it exists, belongs to
    this uid, and is not a symlink. Otherwise create
    $TMPDIR/winrun-<uid> with mode 0700. A fixed shared path would
    let another account plant sockets there first.
    """
    uid = os.getuid()
    cand = os.environ.get('XDG_RUNTIME_DIR', '')
    if cand and private_dir(cand, uid):
        return cand
    base = os.environ.get('TMPDIR') or '/tmp'
    path = os.path.join(base, f'winrun-{uid}')
    if os.path.islink(path):
        raise OSError(f'runtime dir {path} is a symlink')
    os.makedirs(path, mode=0o700, exist_ok=True)
    st = os.stat(path)
    if st.st_uid != uid:
        raise OSError(f'runtime dir {path} is not owned by uid {uid}')
    if st.st_mode & 0o777 != 0o700:
        os.chmod(path, 0o700)
    return path

try:
    XDG = runtime_dir()
except OSError as err:
    # Keep the launcher usable: doctor reports the failure, and Wine
    # runs without XDG_RUNTIME_DIR rather than with a shared one.
    XDG = None
    RUNTIME_DIR_ERROR = str(err)
else:
    RUNTIME_DIR_ERROR = None

def base_env():
    env = dict(os.environ)
    env.update(WINEPREFIX=PREFIX, WINEARCH='win64', DISPLAY=DISPLAY,
               WINEDLLOVERRIDES=CFG['dll_overrides'], WINEDEBUG='-all',
               LIBGL_ALWAYS_SOFTWARE='1',
               LP_NUM_THREADS=os.environ.get('WINAPP_THREADS','1'),
               OMP_NUM_THREADS=os.environ.get('WINAPP_THREADS','1'),
               OPENBLAS_NUM_THREADS=os.environ.get('WINAPP_THREADS','1'),
               MKL_NUM_THREADS=os.environ.get('WINAPP_THREADS','1'),
               MALLOC_ARENA_MAX='2', GALLIUM_DRIVER='llvmpipe')
    # Wine sync: fsync by default on kernels with futex2 waitv
    # (5.16 and newer), esync only with a high file-descriptor
    # limit, server sync otherwise. WINAPP_SYNC=fsync, esync, or
    # off forces one path. Server sync round-trips the wineserver
    # for every wait; fsync waits in the kernel, so multithreaded
    # apps spend less CPU in synchronisation. Measured 1 Jan 2027,
    # hostname.exe CPU stayed at the plain-Wine level with fsync.
    sync = os.environ.get('WINAPP_SYNC', 'auto')
    if sync == 'auto':
        sync = 'off'
        try:
            major, minor = (int(p) for p in
                            os.uname().release.split('.')[:2])
            if (major, minor) >= (5, 16):
                sync = 'fsync'
        except (AttributeError, ValueError):
            pass
        if sync == 'off':
            try:
                import resource
                if resource.getrlimit(resource.RLIMIT_NOFILE)[0] >= 65536:
                    sync = 'esync'
            except (ImportError, OSError, ValueError):
                pass
    if sync == 'fsync':
        env['WINEFSYNC'] = '1'
    elif sync == 'esync':
        env['WINEESYNC'] = '1'
    if os.path.exists(CFG['vulkan_icd']):
        env['VK_ICD_FILENAMES'] = CFG['vulkan_icd']
    for k in list(env):
        if 'proxy' in k.lower():
            del env[k]
    env['http_proxy'] = CFG['proxy_local']
    if XDG:
        env['XDG_RUNTIME_DIR'] = XDG
    else:
        env.pop('XDG_RUNTIME_DIR', None)
    return env

def wait_for(check, timeout=5.0):
    # Poll readiness instead of a fixed sleep. Xvfb is ready in about
    # 0.1 s here; a fixed 2 s sleep wasted the difference on every
    # cold start.
    end = time.time() + timeout
    while time.time() < end:
        if check():
            return True
        time.sleep(0.02)
    return check()

def display_up():
    import subprocess
    # Fast path: the X socket file is enough proof for a local display
    # this lab started. It avoids one xdpyinfo process per run.
    # Measured 1 Jan 2027 with Blender: same result, one less process.
    num = DISPLAY.rsplit(':', 1)[-1].split('.')[0]
    sock = '/tmp/.X11-unix/X' + num
    if os.path.exists(sock):
        # A socket file alone is not proof: after a kill or machine
        # restart it stays behind with no Xvfb behind it, and apps
        # then quit on a dead display. Connect to prove it lives;
        # clear a stale socket and lock so Xvfb can start again.
        import socket
        s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        s.settimeout(1.0)
        try:
            s.connect(sock)
            return True
        except OSError:
            for stale in (sock, '/tmp/.X' + num + '-lock'):
                try:
                    os.unlink(stale)
                except OSError:
                    pass
            return False
        finally:
            s.close()
    try:
        return subprocess.run(['xdpyinfo', '-display', DISPLAY],
                              capture_output=True).returncode == 0
    except FileNotFoundError:
        # No xdpyinfo (setup installs x11-utils): the socket check
        # above is the only proof available, so report down and let
        # ensure_display start Xvfb instead of crashing.
        return False

def display_size():
    """Ukuran layar yang benar-benar aktif, bukan nilai konfigurasi.

    WINAPP_RESOLUTION dan Xorg dual-head dapat membuat layar hidup berbeda
    dari config/default.json. Pemanggil capture wajib memakai angka ini,
    kalau tidak permintaan capture lebih besar dari layar dan gagal.
    """
    import subprocess
    try:
        r = subprocess.run(['xdpyinfo', '-display', DISPLAY], env=base_env(),
                           capture_output=True, text=True, timeout=10)
    except (OSError, subprocess.SubprocessError):
        r = None
    if r is not None and r.returncode == 0:
        for line in r.stdout.splitlines():
            if 'dimensions:' in line:
                size = line.split('dimensions:')[1].split()[0]
                try:
                    w, h = (int(v) for v in size.split('x'))
                    return w, h
                except ValueError:
                    break
    w, h = CFG['resolution']
    return int(w), int(h)


def _start_ticks(pid):
    """Field 22 of /proc/<pid>/stat is the process start time.

    A PID alone is not ownership of a display server: PIDs are reused.
    """
    try:
        with open('/proc/%d/stat' % pid, 'rb') as f:
            data = f.read()
    except OSError:
        return None
    try:
        rest = data.rsplit(b')', 1)[1].split()
    except IndexError:
        return None
    # Field 3 (state) is the first token after the command name, so
    # field 22 (starttime) is token index 19.
    return rest[19].decode() if len(rest) > 19 else None

def _display_record_path():
    return os.path.join(XDG, 'display.pid') if XDG else None

def note_display(proc, name):
    """Record the server this process started, for stop_display."""
    path = _display_record_path()
    pid = getattr(proc, 'pid', None)
    if not path or not pid:
        return
    ticks = _start_ticks(pid) or '0'
    try:
        fd = os.open(path, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
        with os.fdopen(fd, 'w') as f:
            f.write('%d %s %s\n' % (pid, ticks, name))
    except OSError:
        pass

def stop_display():
    """Stop the recorded display server. True when this call stopped it.

    The record must match both the process name and the start time.
    A stale record, a reused PID, or a foreign process is left alone.
    """
    path = _display_record_path()
    if not path:
        return False
    try:
        with open(path) as f:
            text = f.read()
    except OSError:
        return False
    try:
        os.unlink(path)
    except OSError:
        pass
    parts = text.split()
    if len(parts) < 3 or parts[2] not in ('Xvfb', 'Xorg'):
        return False
    try:
        pid = int(parts[0])
    except ValueError:
        return False
    if _start_ticks(pid) != parts[1]:
        return False
    if _proc_name(pid) != parts[2]:
        return False
    try:
        os.kill(pid, signal.SIGTERM)
    except OSError:
        return False
    if wait_for(lambda: _proc_name(pid) is None, timeout=2.0):
        return True
    try:
        os.kill(pid, signal.SIGKILL)
    except OSError:
        pass
    wait_for(lambda: _proc_name(pid) is None, timeout=2.0)
    return True

def _proc_name(pid):
    """Process name, or None when the process is gone or a zombie."""
    try:
        with open('/proc/%d/stat' % pid, 'rb') as f:
            data = f.read()
        with open('/proc/%d/comm' % pid) as f:
            name = f.read().strip()
    except OSError:
        return None
    try:
        state = data.rsplit(b')', 1)[1].split()[0]
    except IndexError:
        return None
    if state in (b'Z', b'X'):
        return None
    return name

def ensure_display(dual=False):
    import subprocess
    env = base_env()
    if display_up():
        return None
    if dual:
        p = subprocess.Popen(['Xorg', DISPLAY, '-config',
                              os.path.join(ROOT, 'config', 'xorg-dummy.conf'),
                              '-noreset', '-nolisten', 'tcp', '-noreset'],
                             env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        wait_for(display_up, timeout=10.0)
        # Argumen array, bukan string shell: tidak ada shell yang menafsirkan
        # teks, dan keluaran galat dibuang lewat DEVNULL. Mode yang sudah ada
        # ditolak xrandr; kegagalan itu memang boleh diabaikan.
        mode = '1366x768_60'
        for argv in (['xrandr', '--newmode', mode, '85.50', '1366', '1436',
                      '1579', '1782', '768', '771', '781', '798',
                      '-hsync', '+vsync'],
                     ['xrandr', '--addmode', 'DUMMY1', mode],
                     ['xrandr', '--output', 'DUMMY0', '--mode', '1366x768',
                      '--pos', '0x0'],
                     ['xrandr', '--output', 'DUMMY1', '--mode', mode,
                      '--right-of', 'DUMMY0']):
            try:
                subprocess.run(argv, env=env, stdout=subprocess.DEVNULL,
                               stderr=subprocess.DEVNULL, timeout=10)
            except (OSError, subprocess.SubprocessError):
                break
        note_display(p, 'Xorg')
        return p
    res = os.environ.get('WINAPP_RESOLUTION','')
    w, h = (res.split('x') if 'x' in res else CFG['resolution'])
    p = subprocess.Popen(['Xvfb', DISPLAY, '-screen', '0', f'{w}x{h}x24', '-nolisten', 'tcp', '-noreset'],
                         env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    wait_for(display_up)
    note_display(p, 'Xvfb')
    return p

def ensure_audio():
    # Fast path: a marker newer than the Pulse socket means a previous
    # run already created war_speaker/war_mic and set the defaults.
    # Skipping five pactl calls saves about 65 ms per audio run
    # (measured 1 Jan 2027). A restarted PipeWire makes a newer
    # socket, which invalidates the marker.
    if not XDG:
        raise SystemExit('winrun: runtime dir: %s' % RUNTIME_DIR_ERROR)
    marker = os.path.join(XDG, 'winapp-audio-ready')
    sock = os.path.join(XDG, 'pulse', 'native')
    try:
        if os.path.getmtime(marker) >= os.path.getmtime(sock):
            return []
    except OSError:
        pass
    import shutil, subprocess
    env = base_env()
    r = subprocess.run(['pactl', 'info'], env=env, capture_output=True, text=True)
    procs = []
    if r.returncode != 0:
        for cmd in (['pipewire'], ['dbus-run-session', '--', 'wireplumber'], ['pipewire-pulse']):
            if shutil.which(cmd[0]):
                procs.append(subprocess.Popen(cmd, env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL))
        wait_for(lambda: subprocess.run(['pactl', 'info'], env=env,
                                        capture_output=True).returncode == 0,
                 timeout=10.0)
    out = subprocess.run(['pactl', 'list', 'short', 'sinks'], env=env, capture_output=True, text=True).stdout
    if 'war_speaker' not in out:
        subprocess.run(['pactl', 'load-module', 'module-null-sink', 'sink_name=war_speaker'],
                       env=env, capture_output=True)
        subprocess.run(['pactl', 'load-module', 'module-virtual-source',
                        'source_name=war_mic', 'master=war_speaker.monitor'],
                       env=env, capture_output=True)
        subprocess.run(['pactl', 'set-sink-volume', 'war_speaker', '100%'], env=env, capture_output=True)
    # Make virtual devices the defaults so Wine apps pick them up.
    subprocess.run(['pactl', 'set-default-sink', 'war_speaker'], env=env, capture_output=True)
    subprocess.run(['pactl', 'set-default-source', 'war_mic'], env=env, capture_output=True)
    try:
        open(marker, 'w').close()
    except OSError:
        pass
    return procs

def ensure_proxy():
    import subprocess
    env = dict(os.environ)
    r = subprocess.run(['bash', '-c', 'exec 3<>/dev/tcp/127.0.0.1/18080'], capture_output=True)
    if r.returncode == 0:
        return None
    bridge = os.path.join(ROOT, CFG['proxy_bridge'])
    if not os.path.exists(bridge):
        return None
    # The Rust launcher carries the same proxy bridge (winrun proxy).
    # Prefer it: no Python interpreter stays resident for the tunnel.
    rust = os.path.join(ROOT, 'services', 'winrun-rs')
    cmd = [rust, 'proxy'] if os.access(rust, os.X_OK) \
        else [sys.executable, bridge]
    p = subprocess.Popen(cmd, env=env,
                         stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    wait_for(lambda: subprocess.run(
        ['bash', '-c', 'exec 3<>/dev/tcp/127.0.0.1/18080'],
        capture_output=True).returncode == 0)
    return p

def delay_seconds(args):
    """Nilai --delay dalam detik, atau None bila tidak ada."""
    for i, a in enumerate(args):
        if a == '--delay':
            v = args[i + 1]
        elif a.startswith('--delay='):
            v = a.split('=', 1)[1]
        else:
            continue
        return int(v)
    return None

def validate_delay(args):
    for i, a in enumerate(args):
        if a == '--delay' or a.startswith('--delay='):
            if a == '--delay' and i + 1 >= len(args):
                print('winrun: --delay needs a value in seconds', file=sys.stderr); return False
            v = args[i + 1] if a == '--delay' else a.split('=', 1)[1]
            if not v.isascii() or not v.isdigit() or int(v) > 60:
                print(f'winrun: --delay must be an integer from 0 to 60, got: {v}', file=sys.stderr)
                return False
    return True

def validate_toast(args):
    if '--toast' not in args:
        return True
    i = args.index('--toast')
    if i + 2 >= len(args) or not args[i + 1] or not args[i + 2]:
        print('winrun: --toast needs a title and a body', file=sys.stderr); return False
    return True

def strip_launcher_flags(args):
    """Buang flag milik winrun. Aplikasi Windows tidak boleh melihatnya."""
    out, i = [], 0
    while i < len(args):
        a = args[i]
        if a in ('--dual', '--audio', '--no-display'):
            i += 1
        elif a == '--toast':
            i += 3
        elif a == '--delay':
            i += 2
        elif a.startswith('--delay='):
            i += 1
        else:
            out.append(a)
            i += 1
    return out

def toast_forward(args):
    import shutil, subprocess
    if '--toast' in args:
        i = args.index('--toast')
        title = args[i + 1] if i + 1 < len(args) else ''
        body = args[i + 2] if i + 2 < len(args) else ''
        if title and shutil.which('notify-send'):
            subprocess.run(['notify-send', title, body], capture_output=True)

def prefix_matches(environ, want):
    """True when the WINEPREFIX entry of a /proc environ block is want.

    Same rules as the Rust launcher. Paths are canonicalized when they
    exist, so a trailing slash or a symlinked prefix still matches. The
    last entry wins, matching getenv. A relative or unreadable value
    counts as no match: a wrong guess costs one warmup, a wrong match
    skips it.
    """
    raw = None
    for kv in environ.split(b'\0'):
        if kv.startswith(b'WINEPREFIX='):
            raw = kv[len(b'WINEPREFIX='):]
    if not raw:
        return False
    try:
        text = raw.decode('utf-8')
    except UnicodeDecodeError:
        return False
    if not os.path.isabs(text):
        return False
    def norm(path):
        if os.path.exists(path):
            return os.path.realpath(path)
        return path.rstrip('/') or '/'
    return norm(text) == norm(want)

def _marker_path():
    h = 0xcbf29ce484222325
    for byte in PREFIX.encode():
        h = ((h ^ byte) * 0x100000001b3) & 0xFFFFFFFFFFFFFFFF
    return os.path.join(runtime_dir(), 'winrun-server-%016x' % h)


def _pid_is_server(pid):
    try:
        with open('/proc/%s/cmdline' % pid, 'rb') as f:
            first = f.read().split(b'\0')[0]
        if not first.endswith(b'wineserver'):
            return False
        with open('/proc/%s/environ' % pid, 'rb') as f:
            return prefix_matches(f.read(), PREFIX)
    except OSError:
        return False


def marker_live():
    """True when persistence was already asserted for a live server.

    Skips the wineserver -p spawn and the full /proc scan on warm
    runs. A stale marker falls back to the full path.
    """
    try:
        with open(_marker_path()) as f:
            return _pid_is_server(f.read().strip())
    except (OSError, ValueError):
        return False


def write_marker():
    try:
        for name in os.listdir('/proc'):
            if name.isdigit() and _pid_is_server(name):
                with open(_marker_path(), 'w') as f:
                    f.write(name)
                return
    except OSError:
        pass


def server_running(prefix=None):
    """True when a wineserver for this prefix is already resident.

    A wineserver from another prefix used to count as ours, which
    skipped the warmup and left the app waiting for its own services.
    """
    want = PREFIX if prefix is None else prefix
    try:
        names = os.listdir('/proc')
    except OSError:
        return False
    for name in names:
        if not name.isdigit():
            continue
        try:
            with open('/proc/%s/cmdline' % name, 'rb') as f:
                first = f.read().split(b'\0')[0]
        except OSError:
            continue
        if not first.endswith(b'wineserver'):
            continue
        try:
            with open('/proc/%s/environ' % name, 'rb') as f:
                environ = f.read()
        except OSError:
            continue
        if prefix_matches(environ, want):
            return True
    return False

# PE inspection, mirroring rust/winapp/src/pe.rs: architecture,
# subsystem, .NET, imported DLLs. Lets the launcher route installers
# and batch files, skip the display for console apps, warn about
# missing runtime DLLs, and reject a foreign CPU clearly.
_PE_ARCH = {0x8664: 'x86_64', 0x014c: 'x86', 0xaa64: 'arm64',
            0x01c0: 'arm', 0x01c4: 'arm', 0x0200: 'ia64'}

def pe_inspect(path):
    try:
        with open(path, 'rb') as f:
            data = f.read(0x100000)
            if len(data) < 0x40 or data[:2] != b'MZ':
                return None
            import struct
            pe = struct.unpack_from('<I', data, 0x3c)[0]
            if data[pe:pe + 4] != b'PE\0\0':
                return None
            coff = pe + 4
            machine, sections = struct.unpack_from('<HH', data, coff)
            opt_size, chars = struct.unpack_from('<HH', data, coff + 16)
            opt = coff + 20
            magic = struct.unpack_from('<H', data, opt)[0]
            if magic not in (0x20b, 0x10b):
                return None
            subsystem = {2: 'gui', 3: 'console'}.get(
                struct.unpack_from('<H', data, opt + 68)[0], 'other')
            dirs = opt + (112 if magic == 0x20b else 96)
            def directory(index):
                return struct.unpack_from('<II', data, dirs + index * 8)
            dotnet = directory(14)[0] != 0
            table = opt + opt_size
            spans = []
            for i in range(min(sections, 96)):
                at = table + i * 40
                vsize, vaddr = struct.unpack_from('<II', data, at + 8)
                raw = struct.unpack_from('<I', data, at + 20)[0]
                spans.append((vaddr, max(vsize, 1), raw))
            def to_offset(rva):
                for vaddr, vsize, raw in spans:
                    if vaddr <= rva < vaddr + vsize:
                        return raw + (rva - vaddr)
                return rva if rva < table + sections * 40 else None
            imports = []
            rva = directory(1)[0]
            if rva:
                at = to_offset(rva)
                for _ in range(512):
                    if at is None:
                        break
                    f.seek(at + 12)
                    name_rva = struct.unpack('<I', f.read(4))[0]
                    if not name_rva:
                        break
                    off = to_offset(name_rva)
                    if off is not None:
                        f.seek(off)
                        name = f.read(256).split(b'\0')[0]
                        if name:
                            imports.append(name.decode('ascii', 'replace').lower())
                    at += 20
            return {'arch': _PE_ARCH.get(machine, 'unknown'),
                    'subsystem': subsystem, 'dotnet': dotnet,
                    'dll': bool(chars & 0x2000),
                    'imports': sorted(set(imports))}
    except (OSError, Exception):
        return None

def host_can_run(arch):
    import platform
    host = platform.machine()
    if host in ('x86_64', 'AMD64'):
        return arch in ('x86_64', 'x86')
    if host in ('aarch64', 'arm64'):
        return arch == 'arm64'
    return arch == host

def pe_route(path):
    ext = os.path.splitext(path)[1].lower()
    return {'.msi': 'msiexec', '.bat': 'cmd', '.cmd': 'cmd',
            '.lnk': 'start', '.url': 'start'}.get(ext, 'direct')

def _dll_hint(dll):
    stem = dll[:-4] if dll.endswith('.dll') else dll
    if stem.startswith(('msvcp', 'vcruntime', 'msvcr')):
        return 'Microsoft Visual C++ runtime'
    if stem.startswith(('d3dx', 'xaudio', 'xinput')):
        return 'DirectX runtime'
    if stem == 'ucrtbase' or stem.startswith('api-ms-win-crt'):
        return 'Universal C runtime'
    if stem.startswith(('mscoree', 'mscorlib')):
        return '.NET runtime'
    return None

def missing_imports(info, app_dir):
    search = [app_dir,
              os.path.join(PREFIX, 'drive_c/windows/system32'),
              os.path.join(PREFIX, 'drive_c/windows/syswow64'),
              os.path.join(ROOT, 'runtime/wine/lib/wine/x86_64-windows'),
              os.path.join(ROOT, 'runtime/wine/lib/wine/i386-windows')]
    found = set()
    for d in search:
        try:
            found.update(n.lower() for n in os.listdir(d))
        except OSError:
            pass
    out = []
    for dll in info['imports']:
        if dll.startswith(('api-ms-', 'ext-ms-')) or dll in found:
            continue
        hint = _dll_hint(dll)
        out.append(f'{dll} ({hint})' if hint else dll)
    return out

def probe_file(path, as_json=False):
    route = pe_route(path)
    info = pe_inspect(path)
    if info is None:
        if as_json:
            import json
            print(json.dumps({'file': path, 'pe': False, 'route': route}))
        else:
            print(f'file: {path}\npe: false (not a Windows PE binary)\nroute: {route}')
        return 0 if route != 'direct' else 2
    runnable = host_can_run(info['arch']) and not info['dll']
    if as_json:
        import json
        print(json.dumps({'file': path, 'route': route,
                          'runnable': runnable, **info}))
    else:
        print(f"file: {path}\narch: {info['arch']}\nsubsystem: {info['subsystem']}\n"
              f"dotnet: {str(info['dotnet']).lower()}\nroute: {route}\n"
              f"runnable: {str(runnable).lower()}\nimports: {', '.join(info['imports'])}")
    return 0 if runnable else 2

def run_app(exe, args, is_app=False):
    if is_app and not (validate_delay(args) and validate_toast(args)):
        return 2
    cli_only = any(a in args for a in ('--version','--help','-h'))
    info = pe_inspect(exe)
    if info is not None:
        if not host_can_run(info['arch']):
            print(f"winrun: {exe} is a {info['arch']} Windows binary; this host "
                  'cannot run it through Wine (no CPU emulation is shipped)',
                  file=sys.stderr)
            return 2
        if info['dll']:
            print(f'winrun: {exe} is a DLL, not an app; run its host program instead',
                  file=sys.stderr)
            return 2
        missing = missing_imports(info, os.path.dirname(exe) or '.')
        if missing:
            print('winrun: warning: imported DLLs not found beside the app or '
                  f"in the prefix: {', '.join(missing)}", file=sys.stderr)
            print('winrun: install the runtime into the prefix or copy the DLLs '
                  'beside the app; continuing', file=sys.stderr)
        if info['dotnet']:
            print('winrun: note: .NET app; Wine Mono or a .NET runtime in the '
                  'prefix is required', file=sys.stderr)
    # Background work that needs no window can skip the virtual display
    # entirely and save its RAM (Xvfb measured about 59 MB RSS here).
    # Opt in per run: winrun run App.exe --no-display -b ...
    # Proven 1 Jan 2027: Blender 5.3.1 Cycles background render passes
    # with no display at all.
    no_display = '--no-display' in args or os.environ.get('WINAPP_NO_DISPLAY') == '1' \
        or (info is not None and info['subsystem'] == 'console'
            and '--dual' not in args and '--audio' not in args)
    need_audio = any(a.startswith(('--record','--self-check','--encode')) or a=='--audio' for a in args)
    if not cli_only and not no_display:
        ensure_display(dual='--dual' in args)
    if need_audio:
        ensure_audio()
    if '--check-update' in args:
        ensure_proxy()
    if is_app:
        toast_forward(args)
    wait_s = delay_seconds(args) if is_app else None
    args = strip_launcher_flags(args)
    if wait_s:
        time.sleep(wait_s)
    env = base_env()
    # Vulkan compat layer: hides VK_KHR_maintenance4, whose
    # vkGetDeviceBufferMemoryRequirementsKHR crashes in Wine's unix
    # call (Blender 5.3.1 GUI Vulkan, traced 1 Jan 2027). Built by
    # setup when a C compiler is present. Auto for blender.exe,
    # opt in for other apps with WINAPP_VULKAN_COMPAT=1.
    layer_dir = os.path.join(ROOT, 'services')
    # Auto only for a GUI run: a background or CLI run gains nothing
    # from the layer and still pays Vulkan loader work. Explicit
    # WINAPP_VULKAN_COMPAT=1 always enables it, =0 never does.
    compat = os.environ.get('WINAPP_VULKAN_COMPAT', '')
    if (compat == '1'
            or (compat != '0' and not no_display and not cli_only
                and os.path.basename(exe).lower() == 'blender.exe')) \
            and os.path.exists(os.path.join(layer_dir, 'libvk_compat.so')):
        env['VK_ADD_LAYER_PATH'] = layer_dir
        prev = env.get('VK_INSTANCE_LAYERS', '')
        env['VK_INSTANCE_LAYERS'] = (prev + ':' if prev else '') + 'VK_LAYER_WINAPP_compat'
    if no_display:
        env['DISPLAY'] = ''
    # Persistent wineserver: keep the server and its services resident
    # between trials. Plain Wine pays full session boot and shutdown on
    # every run (measured 1 Jan 2027: hostname.exe wall 1.7 to 5.5 s
    # cold, 0.037 s with a persistent server, about 45x faster).
    # `winrun stop` ends it. WINAPP_PERSIST=0 opts out. Cold start
    # warms up through a detached wineboot with null stdio, so the
    # resident services never hold the app's stdout pipe open.
    if os.environ.get('WINAPP_PERSIST', '1') != '0':
        import subprocess
        try:
            if not marker_live():
                warm = server_running()
                subprocess.run([WINESERVER, '-p'], env=env,
                               stdin=subprocess.DEVNULL,
                               stdout=subprocess.DEVNULL,
                               stderr=subprocess.DEVNULL)
                if not warm:
                    subprocess.run([WINE, 'wineboot', '--init'], env=env,
                                   stdin=subprocess.DEVNULL,
                                   stdout=subprocess.DEVNULL,
                                   stderr=subprocess.DEVNULL)
                write_marker()
        except OSError:
            pass
    # No forced nice level: on a dedicated agent or VPS the app under
    # test should not run at the lowest priority while plain Wine
    # runs at normal priority. Set WINAPP_NICE=19 to be polite on a
    # shared machine.
    nice = os.environ.get('WINAPP_NICE', '')
    if nice.lstrip('-').isdigit():
        try:
            os.nice(int(nice))
        except OSError:
            pass
    # Replace this process with Wine. The launcher leaves RAM and the
    # exit code is Wine's own.
    route = pe_route(exe)
    wine_args = {'msiexec': ['msiexec', '/i', exe],
                 'cmd': ['cmd', '/c', exe],
                 'start': ['start', exe]}.get(route, [exe])
    try:
        os.execvpe(WINE, [WINE] + wine_args + args, env)
    except FileNotFoundError:
        print('winrun: Wine is not installed. Run: winrun setup', file=sys.stderr)
        return 1
    except PermissionError:
        print(f'winrun: cannot execute {WINE}', file=sys.stderr)
        return 1

def doctor(as_json=False):
    import shutil
    checks = []
    info = []
    def add(name, ok, detail):
        checks.append((name, ok, detail))
        if not as_json:
            print(('PASS' if ok else 'FAIL'), name, '-', detail)
    def note(kind, name, detail):
        info.append((kind, name, detail))
        if not as_json:
            print('INFO', kind, name, detail)
    add('wine', os.path.exists(WINE) or bool(shutil.which('wine')), WINE if os.path.exists(WINE) else (shutil.which('wine') or 'not found'))
    note('prefix', PREFIX, 'ready' if os.path.exists(os.path.join(PREFIX,'system.reg')) else 'will be created on first run')
    for dll in ('mfreadwrite.dll', 'winhttp.dll'):
        p = os.path.join(PREFIX, 'drive_c/windows/system32', dll)
        note('patch', dll, 'present' if os.path.exists(p) else 'not built, see patches/')
    if XDG:
        add('runtime dir', stat.S_IMODE(os.lstat(XDG).st_mode) == 0o700,
            '%s mode %o' % (XDG, stat.S_IMODE(os.lstat(XDG).st_mode)))
    else:
        add('runtime dir', False, RUNTIME_DIR_ERROR or 'not resolved')
    note('explorer balloon patch', 'explorer.exe', 'present' if os.path.exists(os.path.join(ROOT,'runtime/wine/lib/wine/x86_64-windows/explorer.exe')) else 'not built, see patches/explorer-patch')
    for tool in ('ffmpeg', 'ffprobe', 'Xvfb', 'xdotool', 'xdpyinfo', 'pipewire', 'pactl', 'vulkaninfo'):
        add('tool ' + tool, shutil.which(tool) is not None, shutil.which(tool) or 'not found')
    for dev in ('/dev/snd', '/dev/dri', '/dev/kvm'):
        note('hardware', dev, 'present' if os.path.exists(dev) else 'absent, native proof is not possible here')
    p = sum(1 for _, ok, _ in checks if ok)
    if as_json:
        import json
        print(json.dumps({'tool': 'winrun-lab', 'command': 'doctor',
            'passed': p, 'total': len(checks),
            'checks': [{'name': n, 'ok': ok, 'detail': d} for n, ok, d in checks],
            'info': [{'kind': k, 'name': n, 'detail': d} for k, n, d in info]}))
    else:
        print(f'doctor {p}/{len(checks)} passed')
    return 0 if p == len(checks) else 1


def probe(as_json=False):
    """Light capability matrix. Starts no display, audio, or Wine."""
    import shutil
    rows = []
    def add(name, status, detail):
        rows.append((name, status, detail))
        if not as_json:
            print(f'{status:9} {name} - {detail}')
    for dev, label in (('/dev/dri','GPU device'), ('/dev/snd','sound device'), ('/dev/kvm','KVM device')):
        add(label, 'PRESENT' if os.path.exists(dev) else 'ABSENT', dev)
    icd_dir = '/usr/share/vulkan/icd.d'
    icds = sorted(os.listdir(icd_dir)) if os.path.isdir(icd_dir) else []
    add('lavapipe Vulkan (software)', 'PRESENT' if 'lvp_icd.json' in icds else 'ABSENT', 'CPU rasterizer, not a GPU')
    add('Vulkan compat layer', 'PRESENT' if os.path.exists(os.path.join(ROOT,'services','libvk_compat.so')) else 'ABSENT', 'hides VK_KHR_maintenance4; Blender GUI Vulkan in Wine, auto for blender.exe')
    add('native MIT-SHM capture', 'PRESENT' if os.access(os.path.join(ROOT,'services','wlab-capture'), os.X_OK) else 'ABSENT', 'services/wlab-capture, built by setup when cargo is present; ffmpeg path otherwise')
    add('gfxstream/virtio ICD', 'PRESENT' if any('gfxstream' in i or 'virtio' in i for i in icds) else 'ABSENT',
        'needs a host GPU device to work')
    add('DXGI DuplicateOutput', 'WINE-NO', 'E_NOTIMPL in Wine; virtual alternative: winrun vcapture')
    add('Windows Graphics Capture', 'WINE-NO', 'class not registered in Wine; virtual alternative: winrun vcapture')
    add('GDI BitBlt/PrintWindow', 'FALLBACK', 'in-app capture under Wine; GPU content can be black')
    for tool in ('pipewire','pactl','ffmpeg','Xvfb'):
        add('tool ' + tool, 'PRESENT' if shutil.which(tool) else 'ABSENT', shutil.which(tool) or 'not found')
    add('virtual mic/speaker', 'VIRTUAL', 'PipeWire war_speaker/war_mic via winrun services audio')
    if as_json:
        import json
        print(json.dumps({'tool': 'winrun-lab', 'command': 'probe',
            'rows': [{'name': n, 'status': s, 'detail': d} for n, s, d in rows],
            'note': 'virtual and software paths are not real hardware'}))
    else:
        print(f'probe {len(rows)} rows; virtual and software paths are not real hardware')
    return 0

def _proc_start(pid):
    """Field 22 of /proc/<pid>/stat: start time in clock ticks since boot."""
    try:
        with open(f'/proc/{pid}/stat', 'rb') as fh:
            text = fh.read().decode('ascii', 'replace')
    except OSError:
        return None
    fields = text.rsplit(')', 1)[-1].split()
    try:
        return int(fields[19])
    except (IndexError, ValueError):
        return None

JOINERS = ('capture', 'vcapture', 'services')

def lock_instance(cmd):
    """One session per runtime dir, same record format as the Rust launcher.

    setup and run own the session. capture, vcapture, and services join
    a live session, because recording the running app is the normal
    workflow. They still refuse while setup owns the lock. The record
    holds pid and start time, so a recycled pid does not count as a
    live owner. Returns (lock path, record), or None when joining or
    when WINRUN_PARALLEL=1. WINRUN_PARALLEL=0 keeps the lock.
    """
    if os.environ.get('WINRUN_PARALLEL') == '1':
        return None
    path = os.path.join(runtime_dir(), 'instance.lock')
    me = os.getpid()
    my_start = _proc_start(me)
    if not my_start:
        raise SystemExit(
            'winrun: instance lock: cannot read own start time from /proc')
    body = f'{me} {my_start} {cmd}\n'
    # A creator makes the file before it writes the record, so an empty
    # or partial record gets a short grace period before it counts as
    # stale. Without it, a second process could delete a live lock in
    # the window between create and write.
    import time
    grace = 0
    for _ in range(30):
        try:
            fd = os.open(path, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
        except FileExistsError:
            try:
                with open(path) as fh:
                    text = fh.read()
            except OSError:
                text = ''
            parts = text.split()
            try:
                pid, start = int(parts[0]), int(parts[1])
            except (IndexError, ValueError):
                pid, start = 0, 0
            owner = parts[2] if len(parts) > 2 else 'unknown'
            if not owner.isascii() or not owner.isalnum():
                owner = 'unknown'
            if pid and start and _proc_start(pid) == start:
                if cmd in JOINERS and owner != 'setup':
                    return None
                raise SystemExit(
                    f'winrun: another instance is running (pid {pid}, '
                    f'command {owner}). Stop it first: winrun stop. '
                    'Parallel runs: set WINRUN_PARALLEL=1')
            if (not pid or not start) and grace < 10:
                grace += 1
                time.sleep(0.02)
                continue
            # Stale record. Remove it only while it still holds the
            # record we read, so a successor keeps its lock.
            try:
                with open(path) as fh:
                    current = fh.read()
            except OSError:
                current = None
            if current == text:
                try:
                    os.unlink(path)
                except OSError:
                    pass
            continue
        with os.fdopen(fd, 'w') as fh:
            fh.write(body)
        return (path, body)
    raise SystemExit('winrun: instance lock: could not take the lock')

def release_instance(held):
    if not held:
        return
    path, body = held
    try:
        with open(path) as fh:
            if fh.read() != body:
                return
    except OSError:
        return
    try:
        os.unlink(path)
    except OSError:
        pass

def _main(argv):
    import subprocess
    if argv and argv[0] in ('--version', 'version'):
        print('winrun-lab 0.1.0'); return 0
    if not argv or argv[0] in ('-h', '--help', 'help'):
        print(__doc__); return 0
    cmd, rest = argv[0], argv[1:]
    if cmd == 'setup':
        return subprocess.run([sys.executable,
                               os.path.join(ROOT, 'setup.py')] + rest).returncode
    if cmd in ('doctor', 'probe'):
        files = [a for a in rest if a != '--json']
        if cmd == 'probe' and len(files) == 1:
            return probe_file(files[0], '--json' in rest)
        if files:
            print(f'winrun {cmd} [--json]', file=sys.stderr)
            return 2
        return doctor('--json' in rest) if cmd == 'doctor' else probe('--json' in rest)
    if cmd == 'run':
        # Lab flags may come before or after the exe:
        # winrun run --no-display App.exe -b ... works like
        # winrun run App.exe --no-display -b ...
        lab_flags = []
        while rest and rest[0] in ('--no-display', '--dual', '--audio'):
            lab_flags.append(rest.pop(0))
        if not rest:
            print('winrun run [--no-display] <exe> [args]', file=sys.stderr)
            return 2
        # A bare name is a Wine builtin (notepad.exe, cmd.exe).
        exe = rest[0] if '/' not in rest[0] and not os.path.exists(rest[0]) \
            else os.path.abspath(rest[0])
        return run_app(exe, lab_flags + rest[1:], is_app=True)
    if cmd == 'services':
        if rest and rest[0] == 'audio':
            ensure_audio(); print('virtual audio ready: war_speaker and war_mic'); return 0
        if rest and rest[0] == 'display':
            ensure_display(dual='--dual' in rest); print('display ready on', DISPLAY); return 0
        print('winrun services audio|display [--dual]', file=sys.stderr); return 2
    if cmd == 'capture':
        if not rest:
            print('winrun capture <out.mp4> [seconds]', file=sys.stderr); return 2
        seconds = rest[1] if len(rest) > 1 else '3'
        if not seconds.isascii() or not seconds.isdigit() or not 1 <= int(seconds) <= 60:
            print('winrun capture: seconds must be 1 to 60', file=sys.stderr); return 2
        suffix = os.path.splitext(rest[0])[1].lower()
        if suffix not in VIDEO_SUFFIXES:
            print('winrun capture: output must end in %s, not %r'
                  % (', '.join(sorted(VIDEO_SUFFIXES)), suffix or rest[0]), file=sys.stderr)
            return 2
        started = ensure_display()
        try:
            env = base_env()
            w, h = display_size()
            # Linux-side fallback capture. Low frame rate and one encoder
            # thread keep RAM and CPU small on 1 GB machines. This records
            # the Xvfb framebuffer; it is not DXGI or WGC proof.
            return subprocess.run(
                ['nice', '-n', '19', 'ffmpeg', '-hide_banner', '-loglevel', 'error',
                 '-f', 'x11grab', '-framerate', '10', '-video_size', f'{w}x{h}',
                 '-i', DISPLAY, '-t', seconds, '-c:v', 'libx264',
                 '-preset', 'ultrafast', '-threads', '1', '-pix_fmt', 'yuv420p',
                 '-y', os.path.abspath(rest[0])], env=env).returncode
        finally:
            if started:
                stop_display()
    if cmd == 'vcapture':
        started = ensure_display()
        wpx, hpx = display_size()
        # Cheapest capture path first: Rust MIT-SHM helper, then the C
        # ffmpeg-pipe helper, then Python. The chosen helper replaces
        # this process with exec, so the Python launcher (about 12 MB)
        # does not stay in RAM during capture. Set
        # WINAPP_CAPTURE_FALLBACK=1 to keep the subprocess fallback on
        # helper exit 3 (no MIT-SHM) or 4 (size mismatch) instead.
        args = ['--display', DISPLAY, '--size', f'{wpx}x{hpx}'] + rest
        rust = os.path.join(ROOT, 'services', 'wlab-capture')
        native = os.path.join(ROOT, 'services', 'vcapture')
        if os.access(rust, os.X_OK):
            if os.environ.get('WINAPP_CAPTURE_FALLBACK') == '1':
                rc = subprocess.run([rust] + args, env=base_env()).returncode
                if rc not in (3, 4):
                    return rc
                print('wlab-capture: native path unusable here, using ffmpeg path',
                      file=sys.stderr)
            elif not started:
                # The display was already up, so no cleanup is owed and
                # exec keeps the 12 MB launcher out of RAM.
                os.execve(rust, [rust] + args, base_env())
        cmd = [native] if os.access(native, os.X_OK) else [
            sys.executable, os.path.join(ROOT, 'services', 'vcapture.py')]
        if not started:
            os.execve(cmd[0], cmd + args, base_env())
        # This process started the display, so it must stop it. A helper
        # that execs would leave the server behind.
        try:
            return subprocess.run(cmd + args, env=base_env()).returncode
        finally:
            stop_display()
    if cmd == 'stop':
        subprocess.run([WINESERVER, '-k'], env=base_env(), capture_output=True)
        if stop_display():
            print('display server stopped')
        print('wine server stopped'); return 0
    print('unknown command:', cmd, file=sys.stderr)
    print(__doc__, file=sys.stderr)
    return 2

VIDEO_SUFFIXES = ('.mp4', '.mkv', '.mov')

GUARDED = ('setup', 'run', 'services', 'capture', 'vcapture')

def main(argv):
    # stop stays unlocked: it is the way out when an instance holds the lock.
    cmd = argv[0] if argv else ''
    lock = lock_instance(cmd) if cmd in GUARDED else None
    try:
        return _main(argv)
    finally:
        release_instance(lock)

if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
