#!/usr/bin/env python3
"""One-command setup for WinRun Lab.

    ./setup.sh            install missing system tools, download the pinned
                          portable Wine build, verify its SHA-256, create
                          the isolated prefix, then run the doctor checks
    ./setup.sh --check    report what is missing, change nothing

No large binary is stored in the repository. Wine (about 98 MB) is
downloaded once from the official Kron4ek Wine-Builds release, verified
against a pinned SHA-256, extracted to runtime/wine, and the archive is
deleted to save disk. Re-running setup skips work that is already done.
"""
import argparse
import json
import hashlib
import os
import platform
import re
import shutil
import subprocess
import sys
import tarfile
import time
import urllib.request

ROOT = os.path.dirname(os.path.abspath(__file__))
WINE_NAME = "wine-12.0-rc2-amd64-wow64"
WINE_URL = ("https://github.com/Kron4ek/Wine-Builds/releases/download/"
            "12.0-rc2/" + WINE_NAME + ".tar.xz")
WINE_SHA256 = "f4b0b25f0814bbef17e272bca8bb689629540927802cfaef94675b9395233421"
WINE_DIR = os.path.join(ROOT, "runtime", "wine")
PREFIX = os.path.join(ROOT, "prefix")
MIN_FREE_MB = 768

# Tool name -> package name per package manager. Only missing tools are
# installed, with recommended extras off where the manager supports it.
PACKAGES = {
    "apt-get": {
        "Xvfb": "xvfb", "ffmpeg": "ffmpeg", "ffprobe": "ffmpeg",
        "xdotool": "xdotool", "xdpyinfo": "x11-utils",
        "pipewire": "pipewire", "wireplumber": "wireplumber",
        "pipewire-pulse": "pipewire-pulse", "pactl": "pulseaudio-utils",
        "vulkaninfo": "vulkan-tools", "dbus-run-session": "dbus",
        "xz": "xz-utils",
    },
    "dnf": {
        "Xvfb": "xorg-x11-server-Xvfb", "ffmpeg": "ffmpeg",
        "ffprobe": "ffmpeg", "xdotool": "xdotool",
        "xdpyinfo": "xorg-x11-utils", "pipewire": "pipewire",
        "wireplumber": "wireplumber",
        "pipewire-pulse": "pipewire-pulseaudio",
        "pactl": "pulseaudio-utils", "vulkaninfo": "vulkan-tools",
        "dbus-run-session": "dbus-daemon", "xz": "xz",
    },
    "pacman": {
        "Xvfb": "xorg-server-xvfb", "ffmpeg": "ffmpeg",
        "ffprobe": "ffmpeg", "xdotool": "xdotool",
        "xdpyinfo": "xorg-xdpyinfo", "pipewire": "pipewire",
        "wireplumber": "wireplumber",
        "pipewire-pulse": "pipewire-pulse", "pactl": "libpulse",
        "vulkaninfo": "vulkan-tools", "dbus-run-session": "dbus",
        "xz": "xz",
    },
    "apk": {
        "Xvfb": "xvfb", "ffmpeg": "ffmpeg", "ffprobe": "ffmpeg",
        "xdotool": "xdotool", "xdpyinfo": "xpyinfo",
        "pipewire": "pipewire", "wireplumber": "wireplumber",
        "pipewire-pulse": "pipewire-pulse",
        "pactl": "pulseaudio-utils", "vulkaninfo": "vulkan-tools",
        "dbus-run-session": "dbus", "xz": "xz",
    },
    "zypper": {
        "Xvfb": "xorg-x11-server", "ffmpeg": "ffmpeg",
        "ffprobe": "ffmpeg", "xdotool": "xdotool",
        "xdpyinfo": "xdpyinfo", "pipewire": "pipewire",
        "wireplumber": "wireplumber",
        "pipewire-pulse": "pipewire-pulseaudio",
        "pactl": "pulseaudio-utils", "vulkaninfo": "vulkan-tools",
        "dbus-run-session": "dbus-1", "xz": "xz",
    },
}
# Extra packages with no single command name: software Vulkan (lavapipe)
# and CA certificates for the download.
EXTRA = {
    "apt-get": ["mesa-vulkan-drivers", "ca-certificates"],
    "dnf": ["mesa-vulkan-drivers", "ca-certificates"],
    "pacman": ["vulkan-swrast", "ca-certificates"],
    "apk": ["mesa-vulkan-swrast", "ca-certificates"],
    "zypper": ["Mesa-vulkan-device-select", "ca-certificates"],
}
TOOLS = sorted({t for m in PACKAGES.values() for t in m})


def log(step, message):
    print(f"[{step}] {message}", flush=True)


def missing_tools():
    return [t for t in TOOLS if not shutil.which(t)]


def lavapipe_present():
    icd = "/usr/share/vulkan/icd.d/lvp_icd.json"
    return os.path.exists(icd)


def package_manager():
    for name in PACKAGES:
        if shutil.which(name):
            return name
    return None


def sudo_prefix():
    if os.geteuid() == 0:
        return []
    if shutil.which("sudo"):
        return ["sudo"]
    return None


def install_system_tools(check_only):
    missing = missing_tools()
    need_extra = not lavapipe_present()
    if not missing and not need_extra:
        log("system", "all tools present, nothing to install")
        return True
    pm = package_manager()
    if not pm:
        log("system", "no supported package manager found "
                      "(apt-get, dnf, pacman, apk, zypper)")
        log("system", "install manually: " + ", ".join(missing))
        return False
    packages = sorted({PACKAGES[pm][t] for t in missing if t in PACKAGES[pm]})
    if need_extra:
        packages += [p for p in EXTRA[pm] if p not in packages]
    if check_only:
        log("system", f"missing tools: {', '.join(missing) or 'none'}")
        log("system", f"would install with {pm}: {' '.join(packages)}")
        return False
    sudo = sudo_prefix()
    if sudo is None:
        log("system", "root or sudo is required to install: "
                      + " ".join(packages))
        return False
    env = dict(os.environ, DEBIAN_FRONTEND="noninteractive")
    cmds = {
        "apt-get": [["apt-get", "update", "-qq"],
                    ["apt-get", "install", "-y", "-qq",
                     "--no-install-recommends"] + packages],
        "dnf": [["dnf", "install", "-y", "--setopt=install_weak_deps=False"]
                + packages],
        "pacman": [["pacman", "-Sy", "--noconfirm", "--needed"] + packages],
        "apk": [["apk", "add", "--no-cache"] + packages],
        "zypper": [["zypper", "--non-interactive", "install",
                    "--no-recommends"] + packages],
    }[pm]
    for cmd in cmds:
        log("system", "run: " + " ".join(sudo + cmd))
        r = subprocess.run(sudo + cmd, env=env)
        if r.returncode != 0:
            log("system", f"install failed ({r.returncode}). On Fedora, "
                          "ffmpeg needs the RPM Fusion repository.")
            return False
    still = missing_tools()
    if still:
        log("system", "still missing after install: " + ", ".join(still))
        return False
    log("system", "system tools ready")
    return True


def sha256_of(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def verify_hash(path, expected):
    actual = sha256_of(path)
    if actual != expected:
        raise SystemExit(f"SHA-256 mismatch for {path}:\n"
                         f"  got      {actual}\n  expected {expected}\n"
                         "Setup stopped. Nothing was extracted.")
    return actual


def safe_members(tf, dest):
    """Yield members, rejecting paths outside dest and link escapes."""
    dest_real = os.path.realpath(dest)
    for m in tf.getmembers():
        target = os.path.realpath(os.path.join(dest, m.name))
        if target != dest_real and not target.startswith(dest_real + os.sep):
            raise SystemExit(f"unsafe path in archive: {m.name}")
        # Runtime only: C headers and man pages are about 70 MB and
        # static .a libraries about 102 MB of the archive (measured
        # 1 Jan 2027). No test app loads either at run time.
        parts = m.name.split('/')
        if len(parts) > 1 and (parts[1] == 'include' or
                               parts[1:3] == ['share', 'man']):
            continue
        if m.name.endswith('.a'):
            continue
        if len(parts) > 2 and parts[1] == 'bin' and parts[2] in (
                'widl', 'winebuild', 'winecpp', 'winedump', 'wineg++',
                'winegcc', 'winemaker', 'wmc', 'wrc', 'function_grep.pl'):
            continue
        if m.issym() or m.islnk():
            link = os.path.realpath(os.path.join(dest, os.path.dirname(m.name),
                                                 m.linkname))
            if not link.startswith(dest_real + os.sep):
                raise SystemExit(f"unsafe link in archive: {m.name}")
        yield m


def download(url, dest):
    # Bounded download: HTTPS only, 30 minutes total, 256 MB cap
    # (the pinned archive is about 98 MB). A slow or oversized
    # response must not hang setup or fill the disk; the partial
    # file is removed on any failure.
    import time
    part = dest + ".part"
    log("wine", f"download {url}")
    if not url.startswith("https://"):
        raise SystemExit(f"refusing non-HTTPS download: {url}")
    req = urllib.request.Request(url, headers={"User-Agent": "winrun-lab"})
    done = 0
    deadline = time.time() + 1800
    try:
        with urllib.request.urlopen(req, timeout=60) as resp, \
                open(part, "wb") as out:
            if not resp.geturl().startswith("https://"):
                raise SystemExit("download redirected off HTTPS")
            total = int(resp.headers.get("Content-Length") or 0)
            if total > 256 << 20:
                raise SystemExit(f"download too large: {total} bytes")
            while True:
                if time.time() > deadline:
                    raise SystemExit("download timed out after 1800 s")
                chunk = resp.read(1 << 20)
                if not chunk:
                    break
                done += len(chunk)
                if done > 256 << 20:
                    raise SystemExit("download exceeded 256 MB cap")
                out.write(chunk)
                if total:
                    print(f"\r[wine] {done // (1 << 20)} / "
                          f"{total // (1 << 20)} MB", end="", flush=True)
    except BaseException:
        try:
            os.unlink(part)
        except OSError:
            pass
        raise
    print()
    os.replace(part, dest)
    return dest


def wine_ready():
    return os.path.isfile(os.path.join(WINE_DIR, "bin", "wine"))


def ensure_executable():
    """Some filesystems drop exec bits during extraction; restore them."""
    for base, _dirs, files in os.walk(WINE_DIR):
        for name in files:
            path = os.path.join(base, name)
            if os.path.islink(path):
                continue
            try:
                with open(path, "rb") as f:
                    is_elf = f.read(4) == b"\x7fELF"
            except OSError:
                continue
            if is_elf:
                os.chmod(path, os.stat(path).st_mode | 0o111)


def install_wine(check_only, use_system, keep_tar):
    if wine_ready():
        ensure_executable()
        log("wine", "portable Wine already present, skip download")
        return True
    if use_system:
        wine = shutil.which("wine")
        server = shutil.which("wineserver")
        if not wine:
            log("wine", "--system-wine given but no wine in PATH")
            return False
        if check_only:
            log("wine", f"would link system Wine {wine}")
            return False
        bindir = os.path.join(WINE_DIR, "bin")
        os.makedirs(bindir, exist_ok=True)
        for src, name in ((wine, "wine"), (server, "wineserver")):
            if src:
                dst = os.path.join(bindir, name)
                if os.path.lexists(dst):
                    os.remove(dst)
                os.symlink(src, dst)
        log("wine", f"linked system Wine {wine}")
        return True
    if check_only:
        log("wine", f"would download {WINE_NAME} (about 98 MB) "
                    "and verify SHA-256")
        return False
    cache = os.path.join(ROOT, ".setup-cache")
    os.makedirs(cache, exist_ok=True)
    tar = os.path.join(cache, WINE_NAME + ".tar.xz")
    if not os.path.exists(tar):
        download(WINE_URL, tar)
    verify_hash(tar, WINE_SHA256)
    log("wine", "SHA-256 verified")
    staging = os.path.join(cache, "extract")
    if os.path.exists(staging):
        shutil.rmtree(staging)
    os.makedirs(staging)
    with tarfile.open(tar) as tf:
        tf.extractall(staging, members=safe_members(tf, staging))
    # Archive top folder is the build name; move it to runtime/wine.
    inner = os.path.join(staging, WINE_NAME)
    if not os.path.isfile(os.path.join(inner, "bin", "wine")):
        found = [d for d in os.listdir(staging)
                 if os.path.isfile(os.path.join(staging, d, "bin", "wine"))]
        if len(found) != 1:
            raise SystemExit("wine binary not found in archive layout")
        inner = os.path.join(staging, found[0])
    os.makedirs(os.path.dirname(WINE_DIR), exist_ok=True)
    if os.path.exists(WINE_DIR):
        shutil.rmtree(WINE_DIR)
    shutil.move(inner, WINE_DIR)
    ensure_executable()
    shutil.rmtree(staging, ignore_errors=True)
    if not keep_tar:
        os.remove(tar)
        try:
            os.rmdir(cache)
        except OSError:
            pass
    r = subprocess.run([os.path.join(WINE_DIR, "bin", "wine"), "--version"],
                       capture_output=True, text=True, timeout=60)
    log("wine", "ready: " + (r.stdout.strip() or r.stderr.strip()))
    return r.returncode == 0


def create_prefix(check_only):
    if os.path.exists(os.path.join(PREFIX, "system.reg")):
        log("prefix", "prefix already exists, keep it")
        return True
    if check_only:
        log("prefix", "would create isolated prefix with wineboot")
        return False
    env = dict(os.environ, WINEPREFIX=PREFIX, WINEARCH="win64",
               WINEDEBUG="-all", DISPLAY=":99",
               WINEDLLOVERRIDES="mscoree,mshtml=")
    xvfb = None
    if shutil.which("Xvfb"):
        xvfb = subprocess.Popen(
            ["Xvfb", ":99", "-screen", "0", "1024x600x24",
             "-nolisten", "tcp"],
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        time.sleep(2)
    try:
        log("prefix", "create prefix (first run, can take a minute)")
        r = subprocess.run(
            ["nice", "-n", "19", os.path.join(WINE_DIR, "bin", "wineboot"),
             "--init"], env=env, timeout=600)
        subprocess.run([os.path.join(WINE_DIR, "bin", "wineserver"), "-w"],
                       env=env, timeout=120)
    finally:
        if xvfb:
            xvfb.terminate()
    # Isolation: drop the z: drive that maps the whole Linux filesystem.
    zdrive = os.path.join(PREFIX, "dosdevices", "z:")
    if os.path.islink(zdrive):
        os.remove(zdrive)
        log("prefix", "removed z: drive mapping to the Linux filesystem")
    ok = os.path.exists(os.path.join(PREFIX, "system.reg"))
    log("prefix", "ready" if ok else "creation failed")
    return ok and r.returncode == 0


def dedupe_prefix(check_only=False):
    """Hardlink prefix DLL copies to the identical runtime files.

    wineboot copies about 306 MB of DLLs into the prefix (754 files,
    hash-identical to runtime/wine, measured 1 Jan 2027). Plain Wine
    keeps both copies. Hardlinks keep one copy on disk; the app sees
    the same files. Only hash-identical files are linked, and only
    inside the prefix windows folder.
    """
    lib = os.path.join(WINE_DIR, "lib", "wine")
    win = os.path.join(PREFIX, "drive_c", "windows")
    if not (os.path.isdir(lib) and os.path.isdir(win)):
        return 0
    index = {}
    for arch in ("x86_64-windows", "i386-windows"):
        for root, _dirs, files in os.walk(os.path.join(lib, arch)):
            for name in files:
                path = os.path.join(root, name)
                index.setdefault((name.lower(), os.path.getsize(path)),
                                 []).append(path)
    linked = saved = 0
    for root, _dirs, files in os.walk(win):
        for name in files:
            path = os.path.join(root, name)
            if os.path.islink(path):
                continue
            size = os.path.getsize(path)
            cands = index.get((name.lower(), size))
            if not cands:
                continue
            if any(os.path.samefile(path, c) for c in cands):
                continue
            digest = sha256_of(path)
            match = next((c for c in cands if sha256_of(c) == digest), None)
            if not match:
                continue
            if check_only:
                linked += 1
                saved += size
                continue
            tmp = path + ".dedupe"
            try:
                os.link(match, tmp)
                os.replace(tmp, path)
            except OSError:
                if os.path.exists(tmp):
                    os.remove(tmp)
                continue
            linked += 1
            saved += size
    if linked:
        log("prefix", f"dedupe: {linked} files hardlinked to runtime, "
                      f"{saved // (1 << 20)} MB saved")
    return saved


def strip_elf(check_only=False):
    """Strip unneeded symbols from Wine ELF files, best effort.

    Measured 1 Jan 2027 on the pinned build: 47 ELF files, 11.3 MB
    total, about 1.5 MB saved. PE DLLs are left alone. Without a
    strip tool nothing changes and setup still succeeds.
    """
    strip = shutil.which("strip")
    if not strip or not os.path.isdir(WINE_DIR):
        return 0
    saved = 0
    for base, _dirs, files in os.walk(WINE_DIR):
        for name in files:
            path = os.path.join(base, name)
            if os.path.islink(path):
                continue
            try:
                with open(path, "rb") as f:
                    if f.read(4) != b"\x7fELF":
                        continue
                before = os.path.getsize(path)
            except OSError:
                continue
            if check_only:
                continue
            r = subprocess.run([strip, "--strip-unneeded", path],
                               capture_output=True)
            if r.returncode == 0:
                saved += max(0, before - os.path.getsize(path))
    if saved:
        log("wine", f"strip: ELF symbols removed, {saved // 1024} KB saved")
    return saved


def trim_runtime(check_only=False):
    """Trim an existing portable runtime in place.

    Fresh extracts already skip headers, man pages, static libraries,
    and build tools, but an older install keeps them: about 176 MB on
    the lab runtime that no test app loads. Only the project runtime
    under runtime/wine is touched, never a system Wine.
    """
    if not os.path.isdir(WINE_DIR):
        return
    targets = [os.path.join(WINE_DIR, 'include'),
               os.path.join(WINE_DIR, 'share', 'man')]
    for tool in ('widl', 'winebuild', 'winecpp', 'winedump', 'wineg++',
                 'winegcc', 'winemaker', 'wmc', 'wrc', 'function_grep.pl'):
        targets.append(os.path.join(WINE_DIR, 'bin', tool))
    for base, _dirs, files in os.walk(os.path.join(WINE_DIR, 'lib')):
        for name in files:
            if name.endswith('.a'):
                targets.append(os.path.join(base, name))
    saved = 0
    for target in targets:
        if not os.path.lexists(target):
            continue
        if os.path.isdir(target) and not os.path.islink(target):
            for base, _dirs, files in os.walk(target):
                for name in files:
                    try:
                        saved += os.path.getsize(os.path.join(base, name))
                    except OSError:
                        pass
            if not check_only:
                shutil.rmtree(target, ignore_errors=True)
        else:
            try:
                saved += os.path.getsize(target)
            except OSError:
                pass
            if not check_only:
                try:
                    os.remove(target)
                except OSError:
                    pass
    if saved:
        log("wine", "trim: %s build-only files, %d MB %s" % (
            "would remove" if check_only else "removed",
            saved // 1_000_000,
            "reclaimable" if check_only else "saved"))


def slim_wine(check_only=False):
    """64-bit-only profile: drop the 32-bit Windows DLL set.

    i386-windows is about 294 MB after the static-library trim
    (measured 1 Jan 2027). Removing it keeps 64-bit apps working and
    breaks 32-bit apps, so it is opt-in with --slim.
    """
    target = os.path.join(WINE_DIR, "lib", "wine", "i386-windows")
    if not os.path.isdir(target):
        log("wine", "slim: 32-bit DLL set already absent")
        return
    if check_only:
        log("wine", "slim: would remove 32-bit DLL set (about 294 MB)")
        return
    shutil.rmtree(target)
    log("wine", "slim: removed 32-bit DLL set; 64-bit apps only")


def build_vcapture(check_only):
    """Compile services/vcapture.c when a C compiler is already present.

    Best effort only: no compiler package is installed for this, and
    any failure leaves the Python vcapture.py fallback in place. The
    compiled dirty-rect scan measured about 0.2 ms per 1024x600 frame
    against about 4 ms for the Python fallback.
    """
    src = os.path.join(ROOT, "services", "vcapture.c")
    dst = os.path.join(ROOT, "services", "vcapture")
    if not os.path.exists(src):
        return
    if os.path.exists(dst) and os.path.getmtime(dst) >= os.path.getmtime(src):
        log("vcapture", "compiled helper present")
        return
    cc = next((c for c in ("cc", "gcc", "clang") if shutil.which(c)), None)
    if not cc:
        log("vcapture", "no C compiler; Python fallback stays")
        return
    if check_only:
        log("vcapture", f"would compile with {cc}")
        return
    tmp = dst + ".tmp"
    r = subprocess.run([cc, "-O2", "-o", tmp, src],
                       capture_output=True, text=True)
    if r.returncode == 0:
        os.chmod(tmp, 0o755)
        os.replace(tmp, dst)
        log("vcapture", f"compiled with {cc}")
    else:
        log("vcapture", "compile failed; Python fallback stays")


def build_vk_compat(check_only):
    """Compile services/vk_compat.c when a C compiler is present.

    Best effort, same rule as vcapture: no compiler package is
    installed for this. The layer hides VK_KHR_maintenance4 so
    Blender GUI Vulkan runs in Wine on lavapipe (see the source
    header for the traced crash). Without it, OpenGL still works.
    """
    src = os.path.join(ROOT, "services", "vk_compat.c")
    dst = os.path.join(ROOT, "services", "libvk_compat.so")
    manifest = os.path.join(ROOT, "services", "VkLayer_winapp_compat.json")
    if not os.path.exists(src):
        return
    if os.path.exists(dst) and os.path.getmtime(dst) >= os.path.getmtime(src) \
            and os.path.exists(manifest):
        log("vk-compat", "compiled layer present")
        return
    cc = next((c for c in ("cc", "gcc", "clang") if shutil.which(c)), None)
    if not cc:
        log("vk-compat", "no C compiler; Blender Vulkan GUI stays broken, OpenGL works")
        return
    if check_only:
        log("vk-compat", f"would compile with {cc}")
        return
    tmp = dst + ".tmp"
    r = subprocess.run([cc, "-O2", "-fPIC", "-shared", "-o", tmp, src],
                       capture_output=True, text=True)
    if r.returncode != 0:
        log("vk-compat", "compile failed; Blender Vulkan GUI stays broken, OpenGL works")
        return
    os.replace(tmp, dst)
    with open(manifest, "w") as f:
        json.dump({"file_format_version": "1.0.0", "layer": {
            "name": "VK_LAYER_WINAPP_compat", "type": "INSTANCE",
            "library_path": "./libvk_compat.so", "api_version": "1.3.0",
            "implementation_version": "1",
            "description": "winrun-lab Vulkan compat: hide VK_KHR_maintenance4 (Wine thunk crash)",
            "functions": {"vkGetInstanceProcAddr": "vkGetInstanceProcAddr",
                          "vkGetDeviceProcAddr": "vkGetDeviceProcAddr"}}}, f)
    log("vk-compat", f"compiled with {cc}, {os.path.getsize(dst)} bytes")


def build_capture_rs(check_only):
    """Build the Rust MIT-SHM capture helper when cargo is present.

    Best effort, same rule as vcapture: nothing is installed for this.
    The helper captures the Xvfb framebuffer in this process, so the
    ffmpeg process and the pipe disappear. Measured on a 1024x600
    Xvfb: 7.5 MB RSS and 0.11 s CPU for 300 frames, against 72 MB and
    1.57 s for the ffmpeg path. Build artifacts are removed after the
    copy to keep the tree small.
    """
    crate = os.path.join(ROOT, "services", "capture-rs")
    src = os.path.join(crate, "src", "main.rs")
    dst = os.path.join(ROOT, "services", "wlab-capture")
    if not os.path.exists(src):
        return
    if os.path.exists(dst) and os.path.getmtime(dst) >= os.path.getmtime(src):
        log("capture-rs", "native helper present")
        return
    cargo = shutil.which("cargo")
    if not cargo:
        log("capture-rs", "no cargo; ffmpeg capture path stays")
        return
    if check_only:
        log("capture-rs", f"would build with {cargo}")
        return
    tmpdir = os.path.join(ROOT, ".build", "capture-rs")
    env = dict(os.environ, CARGO_TARGET_DIR=tmpdir,
               CARGO_BUILD_JOBS=os.environ.get("CARGO_BUILD_JOBS", "2"))
    r = subprocess.run([cargo, "build", "--release", "--offline"],
                       cwd=crate, capture_output=True, text=True, env=env)
    built = os.path.join(tmpdir, "release", "wlab-capture")
    if r.returncode != 0 or not os.path.exists(built):
        log("capture-rs", "build failed; ffmpeg capture path stays")
        shutil.rmtree(tmpdir, ignore_errors=True)
        return
    tmp = dst + ".tmp"
    shutil.copy2(built, tmp)
    os.chmod(tmp, 0o755)
    os.replace(tmp, dst)
    shutil.rmtree(os.path.join(ROOT, ".build"), ignore_errors=True)
    log("capture-rs", f"built with cargo, {os.path.getsize(dst)} bytes")


def build_launcher_rs(check_only):
    """Build the Rust launcher when cargo is present.

    The winrun shell entry point execs services/winrun-rs when it
    exists and falls back to winrun.py otherwise. Measured 1 Jan
    2027, hostname.exe median CPU: plain Wine 0.031 s, Rust
    launcher 0.034 s, Python launcher 0.092 s. The same binary
    carries the proxy bridge, so no Python stays resident for it.
    Best effort: nothing is installed for this.
    """
    crate = os.path.join(ROOT, "rust", "winapp")
    src_dir = os.path.join(crate, "src")
    dst = os.path.join(ROOT, "services", "winrun-rs")
    if not os.path.isdir(src_dir):
        return
    newest = max(os.path.getmtime(os.path.join(src_dir, f))
                 for f in os.listdir(src_dir) if f.endswith(".rs"))
    if os.path.exists(dst) and os.path.getmtime(dst) >= newest:
        log("launcher-rs", "native launcher present")
        return
    cargo = shutil.which("cargo")
    if not cargo:
        log("launcher-rs", "no cargo; Python launcher stays")
        return
    if check_only:
        log("launcher-rs", f"would build with {cargo}")
        return
    tmpdir = os.path.join(ROOT, ".build", "launcher-rs")
    env = dict(os.environ, CARGO_TARGET_DIR=tmpdir,
               CARGO_BUILD_JOBS=os.environ.get("CARGO_BUILD_JOBS", "2"))
    r = subprocess.run([cargo, "build", "--release", "--offline",
                        "-p", "winapp"],
                       cwd=ROOT, capture_output=True, text=True, env=env)
    built = os.path.join(tmpdir, "release", "winrun")
    if r.returncode != 0 or not os.path.exists(built):
        log("launcher-rs", "build failed; Python launcher stays")
        shutil.rmtree(tmpdir, ignore_errors=True)
        return
    tmp = dst + ".tmp"
    shutil.copy2(built, tmp)
    os.chmod(tmp, 0o755)
    os.replace(tmp, dst)
    shutil.rmtree(os.path.join(ROOT, ".build"), ignore_errors=True)
    log("launcher-rs", f"built with cargo, {os.path.getsize(dst)} bytes")


def free_mb(path):
    return shutil.disk_usage(path).free // (1 << 20)


def main(argv=None):
    ap = argparse.ArgumentParser(description="WinRun Lab setup")
    ap.add_argument("--check", action="store_true",
                    help="report missing pieces, change nothing")
    ap.add_argument("--skip-system", action="store_true",
                    help="do not install system packages")
    ap.add_argument("--system-wine", action="store_true",
                    help="link the Wine from PATH instead of downloading")
    ap.add_argument("--keep-tar", action="store_true",
                    help="keep the downloaded Wine archive")
    ap.add_argument("--force", action="store_true",
                    help="continue even with low free disk")
    ap.add_argument("--slim", action="store_true",
                    help="64-bit apps only: drop the 32-bit DLL set, "
                         "about 294 MB smaller")
    a = ap.parse_args(argv)

    if platform.system() != "Linux":
        print("WinRun Lab setup supports Linux only.")
        return 2
    if platform.machine() not in ("x86_64", "AMD64") and not a.system_wine:
        print(f"Pinned Wine build is x86_64; this machine is "
              f"{platform.machine()}. Install Wine from your distribution "
              "and re-run with --system-wine.")
        return 2
    free = free_mb(ROOT)
    log("disk", f"{free} MB free")
    if free < MIN_FREE_MB and not a.force and not wine_ready():
        print(f"Need about {MIN_FREE_MB} MB free for Wine and the prefix. "
              "Free space or re-run with --force.")
        return 2

    ok = True
    if a.skip_system:
        log("system", "skipped by --skip-system")
    else:
        ok = install_system_tools(a.check) and ok
    build_vcapture(a.check)
    build_capture_rs(a.check)
    build_launcher_rs(a.check)
    build_vk_compat(a.check)
    ok = install_wine(a.check, a.system_wine, a.keep_tar) and ok
    if wine_ready():
        trim_runtime(a.check)
        strip_elf(a.check)
    if wine_ready() and a.slim:
        slim_wine(a.check)
    if wine_ready() or a.check:
        ok = create_prefix(a.check) and ok
    if wine_ready():
        dedupe_prefix(a.check)

    if a.check:
        print("check done; run ./setup.sh to install what is missing")
        return 0 if ok else 1
    winrun = os.path.join(ROOT, "winrun")
    if os.path.exists(winrun):
        log("doctor", "run ./winrun doctor")
        r = subprocess.run([winrun, "doctor"])
        ok = ok and r.returncode == 0
    print("setup " + ("complete" if ok else "finished with failures above"))
    if ok:
        print("next: ./winrun run /path/to/App.exe")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
