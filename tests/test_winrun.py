#!/usr/bin/env python3
"""Uji launcher winrun tanpa Wine, tanpa Xvfb, tanpa jaringan.

Jalankan: python3 -m unittest discover -s tests -v
"""
import contextlib
import importlib.machinery
import importlib.util
import io
import os
import re
import shutil
import sys
import subprocess
import unittest
from unittest import mock

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def load_winrun():
    path = os.path.join(ROOT, 'winrun.py')
    loader = importlib.machinery.SourceFileLoader('winrun_mod', path)
    spec = importlib.util.spec_from_loader('winrun_mod', loader)
    mod = importlib.util.module_from_spec(spec)
    loader.exec_module(mod)
    return mod


class LauncherFlagTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.m = load_winrun()

    def test_strip_removes_launcher_flags(self):
        argv = ['-b', '--toast', 'Judul', 'Isi', '--delay', '5',
                '--delay=7', '--dual', '--audio', 'file.blend']
        self.assertEqual(self.m.strip_launcher_flags(argv), ['-b', 'file.blend'])

    def test_strip_keeps_app_flags(self):
        argv = ['--version', '--no-display', '-P', 'script.py']
        self.assertEqual(self.m.strip_launcher_flags(argv),
                         ['--version', '-P', 'script.py'])

    def test_delay_accepts_equals_form(self):
        self.assertTrue(self.m.validate_delay(['--delay=60']))
        self.assertFalse(self.m.validate_delay(['--delay=61']))
        self.assertFalse(self.m.validate_delay(['--delay']))

    def test_delay_rejects_non_ascii_digits(self):
        self.assertFalse(self.m.validate_delay(['--delay', '²']))
        self.assertFalse(self.m.validate_delay(['--delay', '٣']))

    def test_delay_value_read(self):
        self.assertEqual(self.m.delay_seconds(['--delay', '5']), 5)
        self.assertEqual(self.m.delay_seconds(['--delay=9']), 9)
        self.assertIsNone(self.m.delay_seconds(['-b']))

    def test_toast_needs_title_and_body(self):
        self.assertTrue(self.m.validate_toast(['--toast', 'A', 'B']))
        self.assertFalse(self.m.validate_toast(['--toast', 'A']))
        self.assertFalse(self.m.validate_toast(['--toast']))
        self.assertTrue(self.m.validate_toast(['-b']))


class RunAppTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.m = load_winrun()

    def setUp(self):
        os.environ['WINAPP_NO_DISPLAY'] = '1'
        self.seen = {}

    def tearDown(self):
        os.environ.pop('WINAPP_NO_DISPLAY', None)

    def fake_exec(self, path, argv, env):
        self.seen['path'] = path
        self.seen['argv'] = argv
        self.seen['env'] = env
        return None

    def test_launcher_flags_reach_no_wine_app(self):
        with mock.patch.object(self.m.os, 'execvpe', self.fake_exec), \
                mock.patch.object(self.m.time, 'sleep', lambda s: None), \
                mock.patch.object(shutil, 'which', lambda t: None):
            rc = self.m.main(['run', '/tmp/app.exe', '--toast', 'T', 'B',
                              '--delay', '2', '-b', 'file.blend'])
        self.assertIsNone(rc)
        self.assertEqual(self.seen['argv'][1:],
                         ['/tmp/app.exe', '-b', 'file.blend'])

    def test_bad_delay_blocks_launch(self):
        with mock.patch.object(self.m.os, 'execvpe', self.fake_exec):
            rc = self.m.main(['run', '/tmp/app.exe', '--delay', '999'])
        self.assertEqual(rc, 2)
        self.assertEqual(self.seen, {})

    def test_incomplete_toast_blocks_launch(self):
        with mock.patch.object(self.m.os, 'execvpe', self.fake_exec):
            rc = self.m.main(['run', '/tmp/app.exe', '--toast', 'Judul'])
        self.assertEqual(rc, 2)
        self.assertEqual(self.seen, {})

    def test_background_blender_skips_vulkan_layer(self):
        # --no-display is set in setUp: the compat layer must stay
        # off for background work even for blender.exe.
        with mock.patch.object(self.m.os, 'execvpe', self.fake_exec), \
                mock.patch.object(self.m.os.path, 'exists', lambda p: True):
            self.m.main(['run', '/tmp/blender.exe', '-b', 'scene.blend'])
        self.assertNotIn('VK_INSTANCE_LAYERS', self.seen['env'])

    def test_sync_off_forces_server_sync(self):
        os.environ['WINAPP_SYNC'] = 'off'
        try:
            env = self.m.base_env()
        finally:
            os.environ.pop('WINAPP_SYNC', None)
        self.assertNotIn('WINEFSYNC', env)
        self.assertNotIn('WINEESYNC', env)

    def test_sync_fsync_forced(self):
        os.environ['WINAPP_SYNC'] = 'fsync'
        try:
            env = self.m.base_env()
        finally:
            os.environ.pop('WINAPP_SYNC', None)
        self.assertEqual(env.get('WINEFSYNC'), '1')

    def test_delay_sleeps_before_exec(self):
        slept = []
        with mock.patch.object(self.m.os, 'execvpe', self.fake_exec), \
                mock.patch.object(self.m.time, 'sleep', slept.append):
            self.m.main(['run', '/tmp/app.exe', '--delay=3'])
        self.assertEqual(slept, [3])


class MissingWineTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.m = load_winrun()

    def test_missing_wine_gives_hint_without_traceback(self):
        os.environ['WINAPP_NO_DISPLAY'] = '1'
        try:
            with mock.patch.object(self.m.os, 'execvpe',
                                   side_effect=FileNotFoundError):
                rc = self.m.main(['run', '/tmp/app.exe'])
        finally:
            os.environ.pop('WINAPP_NO_DISPLAY', None)
        self.assertEqual(rc, 1)

    def test_version_flag(self):
        self.assertEqual(self.m.main(['--version']), 0)


class DisplaySizeTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.m = load_winrun()

    def test_reads_live_geometry(self):
        out = 'name of display: :99\n  dimensions:    1024x600 pixels (270x158 millimeters)\n'
        fake = mock.Mock(returncode=0, stdout=out)
        with mock.patch.object(subprocess, 'run', return_value=fake):
            self.assertEqual(self.m.display_size(), (1024, 600))

    def test_falls_back_to_config(self):
        with mock.patch.object(subprocess, 'run',
                               side_effect=OSError('xdpyinfo absent')):
            self.assertEqual(self.m.display_size(),
                             tuple(self.m.CFG['resolution']))


class CaptureSizeTest(unittest.TestCase):
    """vcapture harus memakai ukuran layar hidup, bukan config."""

    @classmethod
    def setUpClass(cls):
        cls.m = load_winrun()

    def test_vcapture_uses_live_size(self):
        seen = {}

        def fake_exec(path, argv, env):
            seen['argv'] = argv
            raise SystemExit(0)

        self.m.CFG['resolution'] = [1366, 768]
        with mock.patch.object(self.m, 'ensure_display', lambda *a, **k: None), \
                mock.patch.object(self.m, 'display_size', lambda: (1024, 600)), \
                mock.patch.object(self.m.os, 'access', lambda p, m: True), \
                mock.patch.object(self.m.os, 'execve', fake_exec):
            with self.assertRaises(SystemExit):
                self.m.main(['vcapture', '--frames', '1'])
        self.assertIn('--size', seen['argv'])
        self.assertEqual(seen['argv'][seen['argv'].index('--size') + 1],
                         '1024x600')

    def test_vcapture_with_started_display_does_not_exec(self):
        """A helper that execs cannot stop the server this call started."""
        calls = {}

        class Done:
            returncode = 0

        def fake_run(argv, env=None, **kw):
            calls['argv'] = argv
            return Done()

        self.m.CFG['resolution'] = [1366, 768]
        started = mock.Mock(name='popen')
        with mock.patch.object(self.m, 'ensure_display', lambda *a, **k: started), \
                mock.patch.object(self.m, 'stop_display', lambda: calls.setdefault('stopped', True)), \
                mock.patch.object(self.m, 'display_size', lambda: (1024, 600)), \
                mock.patch.object(self.m.os, 'access', lambda p, m: True), \
                mock.patch.object(self.m.os, 'execve',
                                  lambda *a: self.fail('execve must not run here')), \
                mock.patch('subprocess.run', fake_run):
            self.assertEqual(self.m.main(['vcapture', '--frames', '1']), 0)
        self.assertTrue(calls.get('stopped'), 'started server must be stopped')
        self.assertIn('--size', calls['argv'])


class DisplayRecordTest(unittest.TestCase):
    """Hentikan hanya server yang dicatat proses ini."""

    @classmethod
    def setUpClass(cls):
        cls.m = load_winrun()

    def setUp(self):
        import os, tempfile, subprocess
        self.tmp = tempfile.mkdtemp(prefix='winrun-rec-')
        self.m.XDG = self.tmp
        # A symlink keeps the process name "Xvfb" without a real server,
        # so the kill path runs in a unit test.
        self.link = os.path.join(self.tmp, 'Xvfb')
        os.symlink('/bin/sleep', self.link)
        self.child = subprocess.Popen([self.link, '30'])

    def tearDown(self):
        import shutil
        self.child.kill()
        self.child.wait()
        shutil.rmtree(self.tmp, ignore_errors=True)

    def record(self, name):
        self.m.note_display(self.child, name)
        return self.m._display_record_path()

    def test_record_has_pid_ticks_name_and_600(self):
        import os, stat as st
        path = self.record('Xvfb')
        text = open(path).read().split()
        self.assertEqual(int(text[0]), self.child.pid)
        self.assertEqual(text[2], 'Xvfb')
        self.assertEqual(st.S_IMODE(os.stat(path).st_mode), 0o600)

    def test_foreign_process_survives(self):
        import subprocess
        other = subprocess.Popen(['/bin/sleep', '30'])
        try:
            self.m.note_display(other, 'Xvfb')
            self.assertFalse(self.m.stop_display(), 'name mismatch must not kill')
            self.assertIsNone(other.poll(), 'sleep must still run')
        finally:
            other.kill()
            other.wait()

    def test_recorded_server_stops(self):
        import os
        path = self.record('Xvfb')
        self.assertTrue(self.m.stop_display())
        self.assertIsNotNone(self.child.wait(timeout=5))
        self.assertFalse(os.path.exists(path), 'record must be consumed')

    def test_stale_record_is_dropped(self):
        import os
        path = self.m._display_record_path()
        open(path, 'w').write('999999 12345 Xvfb\n')
        self.assertFalse(self.m.stop_display())
        self.assertFalse(os.path.exists(path))


class JsonOutputTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.m = load_winrun()

    def test_doctor_json_parses(self):
        import contextlib, io, json
        buf = io.StringIO()
        with contextlib.redirect_stdout(buf):
            self.m.doctor(as_json=True)
        d = json.loads(buf.getvalue())
        self.assertEqual(d['tool'], 'winrun-lab')
        self.assertEqual(d['command'], 'doctor')
        self.assertEqual(d['total'], len(d['checks']))
        self.assertTrue(d['info'])

    def test_probe_json_parses(self):
        import contextlib, io, json
        buf = io.StringIO()
        with contextlib.redirect_stdout(buf):
            rc = self.m.probe(as_json=True)
        d = json.loads(buf.getvalue())
        self.assertEqual(rc, 0)
        self.assertEqual(d['command'], 'probe')
        self.assertGreaterEqual(len(d['rows']), 10)

    def test_bad_json_flag_rejected(self):
        self.assertEqual(self.m.main(['doctor', '--bogus']), 2)
        self.assertEqual(self.m.main(['probe', 'x']), 2)


class RuntimeDirTest(unittest.TestCase):
    """Runtime dir must be private: no shared /tmp path, no symlink."""

    @classmethod
    def setUpClass(cls):
        cls.m = load_winrun()

    def setUp(self):
        import tempfile
        self.base = tempfile.mkdtemp(prefix='winrun-rt-')

    def tearDown(self):
        shutil.rmtree(self.base, ignore_errors=True)

    def test_private_env_dir_is_accepted(self):
        d = os.path.join(self.base, 'xdg')
        os.makedirs(d, mode=0o700)
        with mock.patch.dict(os.environ, {'XDG_RUNTIME_DIR': d, 'TMPDIR': self.base}):
            self.assertEqual(self.m.runtime_dir(), d)

    def test_loose_env_dir_is_rejected(self):
        d = os.path.join(self.base, 'loose')
        os.makedirs(d)
        os.chmod(d, 0o755)
        with mock.patch.dict(os.environ, {'XDG_RUNTIME_DIR': d, 'TMPDIR': self.base}):
            got = self.m.runtime_dir()
        self.assertEqual(got, os.path.join(self.base, 'winrun-%d' % os.getuid()))
        self.assertEqual(os.stat(got).st_mode & 0o777, 0o700)

    def test_symlink_env_dir_is_rejected(self):
        real = os.path.join(self.base, 'real')
        os.makedirs(real, mode=0o700)
        link = os.path.join(self.base, 'link')
        os.symlink(real, link)
        with mock.patch.dict(os.environ, {'XDG_RUNTIME_DIR': link, 'TMPDIR': self.base}):
            got = self.m.runtime_dir()
        self.assertNotEqual(got, link)

    def test_planted_symlink_fallback_fails(self):
        elsewhere = os.path.join(self.base, 'elsewhere')
        os.makedirs(elsewhere)
        planted = os.path.join(self.base, 'winrun-%d' % os.getuid())
        os.symlink(elsewhere, planted)
        with mock.patch.dict(os.environ, {'XDG_RUNTIME_DIR': '', 'TMPDIR': self.base}):
            with self.assertRaises(OSError):
                self.m.runtime_dir()

    def test_base_env_omits_unresolved_dir(self):
        cfg = {'dll_overrides': 'a=b', 'proxy_local': 'http://127.0.0.1:18080',
               'vulkan_icd': '', 'sync': '', 'wineserver': 'wineserver'}
        with mock.patch.object(self.m, 'CFG', cfg), \
                mock.patch.object(self.m, 'XDG', None), \
                mock.patch.object(self.m, 'RUNTIME_DIR_ERROR', 'not private'):
            env = self.m.base_env()
        self.assertNotIn('XDG_RUNTIME_DIR', env)

    def test_doctor_reports_runtime_dir(self):
        import contextlib, io, json
        buf = io.StringIO()
        with contextlib.redirect_stdout(buf):
            self.m.doctor(as_json=True)
        names = [c['name'] for c in json.loads(buf.getvalue())['checks']]
        self.assertIn('runtime dir', names)

class InstanceLockTest(unittest.TestCase):
    """Satu instance per runtime dir. Dua instance berbagi display,
    port proxy, dan prefix, jadi yang kedua harus ditolak."""

    @classmethod
    def setUpClass(cls):
        cls.m = load_winrun()

    def setUp(self):
        import tempfile
        self.rt = tempfile.mkdtemp(prefix='winrun-lock-')
        os.chmod(self.rt, 0o700)
        self.lock = os.path.join(self.rt, 'instance.lock')
        self.env = mock.patch.dict(os.environ, {'XDG_RUNTIME_DIR': self.rt})
        self.env.start()
        os.environ.pop('WINRUN_PARALLEL', None)

    def tearDown(self):
        self.env.stop()
        os.environ.pop('WINRUN_PARALLEL', None)
        shutil.rmtree(self.rt, ignore_errors=True)

    def test_second_instance_is_refused(self):
        held = self.m.lock_instance('run')
        self.assertEqual(held[0], self.lock)
        with self.assertRaises(SystemExit) as ctx:
            self.m.lock_instance('run')
        self.assertIn('another instance is running', str(ctx.exception))
        self.m.release_instance(held)
        self.assertFalse(os.path.exists(self.lock))

    def test_capture_joins_a_running_session_but_not_setup(self):
        held = self.m.lock_instance('run')
        self.assertIsNone(self.m.lock_instance('capture'))
        self.assertIsNone(self.m.lock_instance('vcapture'))
        self.assertIsNone(self.m.lock_instance('services'))
        with self.assertRaises(SystemExit):
            self.m.lock_instance('setup')
        self.m.release_instance(held)
        held = self.m.lock_instance('setup')
        with self.assertRaises(SystemExit):
            self.m.lock_instance('capture')
        self.m.release_instance(held)

    def test_parallel_zero_keeps_the_lock(self):
        os.environ['WINRUN_PARALLEL'] = '0'
        held = self.m.lock_instance('run')
        self.assertIsNotNone(held)
        self.m.release_instance(held)

    def test_release_keeps_a_successor_lock(self):
        held = self.m.lock_instance('run')
        with open(self.lock, 'w') as fh:
            fh.write('%d %d capture\n' % (os.getpid(),
                                           self.m._proc_start(os.getpid())))
        self.m.release_instance(held)
        self.assertTrue(os.path.exists(self.lock))

    def test_stale_record_is_replaced(self):
        # Pid yang tidak ada: proses sebelumnya mati tanpa menghapus berkas.
        with open(self.lock, 'w') as fh:
            fh.write('999999 1 run\n')
        held = self.m.lock_instance('capture')
        with open(self.lock) as fh:
            self.assertTrue(fh.read().startswith('%d ' % os.getpid()))
        self.m.release_instance(held)

    def test_record_from_rust_launcher_is_honoured(self):
        # Format berkas sama dengan peluncur Rust: pid, start, perintah.
        # Rekaman milik proses hidup, jadi instance ini harus ditolak.
        start = self.m._proc_start(os.getpid())
        with open(self.lock, 'w') as fh:
            fh.write('%d %d run\n' % (os.getpid(), start))
        with self.assertRaises(SystemExit) as ctx:
            self.m.lock_instance('run')
        self.assertIn('another instance is running', str(ctx.exception))

    def test_parallel_env_skips_the_lock(self):
        os.environ['WINRUN_PARALLEL'] = '1'
        self.assertIsNone(self.m.lock_instance('run'))
        self.assertFalse(os.path.exists(self.lock))

class PrefixMatchesTest(unittest.TestCase):
    """server_running harus cocok prefix, sama seperti peluncur Rust."""

    @classmethod
    def setUpClass(cls):
        cls.m = load_winrun()

    def test_same_prefix_matches_other_does_not(self):
        env = b'PATH=/usr/bin\0WINEPREFIX=/tmp/satu\0'
        self.assertTrue(self.m.prefix_matches(env, '/tmp/satu'))
        self.assertFalse(self.m.prefix_matches(env, '/tmp/dua'))

    def test_missing_or_empty_is_no_match(self):
        self.assertFalse(self.m.prefix_matches(b'PATH=/usr/bin\0', '/tmp/satu'))
        self.assertFalse(self.m.prefix_matches(b'WINEPREFIX=\0', '/tmp/satu'))

    def test_trailing_slash_and_last_entry_wins(self):
        self.assertTrue(self.m.prefix_matches(
            b'WINEPREFIX=/tmp/satu/\0', '/tmp/satu'))
        env = b'WINEPREFIX=/tmp/dua\0WINEPREFIX=/tmp/satu\0'
        self.assertTrue(self.m.prefix_matches(env, '/tmp/satu'))
        self.assertFalse(self.m.prefix_matches(env, '/tmp/dua'))

    def test_relative_prefix_is_no_match(self):
        self.assertFalse(self.m.prefix_matches(
            b'WINEPREFIX=relative/prefix\0', 'relative/prefix'))


class DisplayStartTest(unittest.TestCase):
    """ensure_display harus jalan di jalur Python, tanpa shell string."""

    @classmethod
    def setUpClass(cls):
        cls.m = load_winrun()

    def _patched(self):
        return [
            mock.patch.object(self.m, 'display_up', lambda: False),
            mock.patch.object(self.m, 'wait_for', lambda *a, **k: None),
            mock.patch.object(self.m, 'base_env', lambda: {}),
        ]

    def test_single_display_starts_xvfb(self):
        seen = {}

        def fake_popen(argv, **kw):
            seen['argv'] = argv
            return object()

        patches = self._patched() + [mock.patch('subprocess.Popen', fake_popen)]
        for p in patches:
            p.start()
            self.addCleanup(p.stop)
        self.assertIsNotNone(self.m.ensure_display(False))
        self.assertEqual(seen['argv'][0], 'Xvfb')

    def test_dual_display_uses_argv_not_shell(self):
        calls = []

        class Done:
            returncode = 0

        def fake_run(argv, **kw):
            calls.append((argv, kw))
            return Done()

        patches = self._patched() + [
            mock.patch('subprocess.Popen', lambda *a, **k: object()),
            mock.patch('subprocess.run', fake_run),
            mock.patch('subprocess.DEVNULL', object()),
        ]
        for p in patches:
            p.start()
            self.addCleanup(p.stop)
        self.m.ensure_display(True)
        self.assertEqual(len(calls), 4)
        for argv, kw in calls:
            self.assertIsInstance(argv, list)
            self.assertNotIn('shell', kw)
            self.assertEqual(argv[0], 'xrandr')


class CaptureSuffixTest(unittest.TestCase):
    """capture harus menolak ekstensi keluaran yang tidak dikenal ffmpeg."""

    @classmethod
    def setUpClass(cls):
        cls.m = load_winrun()

    def test_unknown_suffix_fails_before_the_display_starts(self):
        started = []
        with mock.patch.object(self.m, 'ensure_display',
                               lambda *a, **k: started.append(1)):
            err = io.StringIO()
            with contextlib.redirect_stderr(err):
                rc = self.m.main(['capture', '/tmp/out.jsonl', '1'])
        self.assertEqual(rc, 2)
        self.assertEqual(started, [])
        self.assertIn('output must end in', err.getvalue())
        self.assertIn(".mp4", err.getvalue())

    def test_known_suffixes_reach_ffmpeg(self):
        calls = []
        with mock.patch.object(self.m, 'ensure_display', lambda *a, **k: None), \
                mock.patch.object(self.m, 'display_size', lambda: (1024, 600)), \
                mock.patch('subprocess.run',
                                  lambda argv, **kw: calls.append(argv)
                                  or type('R', (), {'returncode': 0})()):
            for name in ('out.mp4', 'out.MKV', 'out.mov'):
                self.assertEqual(self.m.main(['capture', '/tmp/' + name, '1']), 0)
        self.assertEqual(len(calls), 3)
        self.assertEqual([c[-1] for c in calls],
                         ['/tmp/out.mp4', '/tmp/out.MKV', '/tmp/out.mov'])

class LockTableTest(unittest.TestCase):
    """The two launchers must guard the same commands.

    The rule is written twice: GUARDED and JOINERS in winrun.py, and the
    match arm in rust/winapp/src/main.rs plus joins_session in cfg.rs.
    Two copies drift, so compare them instead of trusting the comments.
    """

    ROOT = ROOT

    @classmethod
    def setUpClass(cls):
        cls.m = load_winrun()

    def _rust(self, name):
        path = os.path.join(self.ROOT, 'rust', 'winapp', 'src', name)
        if not os.path.exists(path):
            self.skipTest('rust sources not present')
        return open(path).read()

    def test_guarded_commands_match(self):
        main_rs = self._rust('main.rs')
        arm = re.search(r'^(\s*)"(\w+)"((?: *\| *"\w+")*) *=> *match *cfg::lock_instance',
                        main_rs, re.M)
        self.assertIsNotNone(arm, 'lock arm not found in main.rs')
        rust = {arm.group(2)} | set(re.findall(r'"(\w+)"', arm.group(3)))
        self.assertEqual(set(self.m.GUARDED), rust)
        self.assertNotIn('stop', rust, 'stop must stay unlocked')

    def test_joiners_match(self):
        cfg_rs = self._rust('cfg.rs')
        body = re.search(r'fn joins_session\(cmd: &str\) -> bool \{\s*(.+?)\n\}',
                         cfg_rs, re.S)
        self.assertIsNotNone(body, 'joins_session not found in cfg.rs')
        rust = set(re.findall(r'"(\w+)"', body.group(1)))
        self.assertEqual(set(self.m.JOINERS), rust)
        self.assertTrue(rust.issubset(set(self.m.GUARDED)))
        self.assertNotIn('setup', rust, 'setup owns the session, never joins')


class PeInspectTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.m = load_winrun()

    def _synthetic(self, machine, subsystem, name=b'KERNEL32.dll'):
        import struct
        b = bytearray(0x400)
        b[0:2] = b'MZ'
        struct.pack_into('<I', b, 0x3c, 0x80)
        b[0x80:0x84] = b'PE\0\0'
        coff = 0x84
        plus = machine in (0x8664, 0xaa64)
        opt_size = 240 if plus else 224
        struct.pack_into('<HH', b, coff, machine, 1)
        struct.pack_into('<H', b, coff + 16, opt_size)
        opt = coff + 20
        struct.pack_into('<H', b, opt, 0x20b if plus else 0x10b)
        struct.pack_into('<H', b, opt + 68, subsystem)
        dirs = opt + (112 if plus else 96)
        struct.pack_into('<II', b, dirs + 8, 0x1000, 40)
        table = opt + opt_size
        struct.pack_into('<II', b, table + 8, 0x200, 0x1000)
        struct.pack_into('<I', b, table + 20, 0x200)
        struct.pack_into('<I', b, 0x20c, 0x1030)
        b[0x230:0x230 + len(name)] = name
        import tempfile
        fd, path = tempfile.mkstemp(suffix='.exe')
        with os.fdopen(fd, 'wb') as f:
            f.write(bytes(b))
        self.addCleanup(os.unlink, path)
        return path

    def test_gui_x64_imports(self):
        info = self.m.pe_inspect(self._synthetic(0x8664, 2))
        self.assertEqual(info['arch'], 'x86_64')
        self.assertEqual(info['subsystem'], 'gui')
        self.assertEqual(info['imports'], ['kernel32.dll'])

    def test_console_x86_and_arm64(self):
        info = self.m.pe_inspect(self._synthetic(0x014c, 3, b'msvcrt.dll'))
        self.assertEqual((info['arch'], info['subsystem']), ('x86', 'console'))
        info = self.m.pe_inspect(self._synthetic(0xaa64, 2))
        self.assertEqual(info['arch'], 'arm64')

    def test_non_pe_and_routes(self):
        self.assertIsNone(self.m.pe_inspect('/nonexistent/App.exe'))
        self.assertEqual(self.m.pe_route('setup.msi'), 'msiexec')
        self.assertEqual(self.m.pe_route('go.BAT'), 'cmd')
        self.assertEqual(self.m.pe_route('App.lnk'), 'start')
        self.assertEqual(self.m.pe_route('App.exe'), 'direct')
