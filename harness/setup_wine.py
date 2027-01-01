#!/usr/bin/env python3
"""Set up portable Wine from an official source with hash verification.

Proven build on this VM: Kron4ek Wine builds, wine-12.0-rc2-amd64-wow64,
tar SHA-256 f4b0b25f0814bbef17e272bca8bb689629540927802cfaef94675b9395233421.
Download only from the official release page of the chosen build project.
A hash mismatch stops the setup. Nothing is extracted before verification.
"""
import argparse, hashlib, os, subprocess, sys, tarfile
import urllib.parse, urllib.request

KNOWN = {
    'wine-12.0-rc2-amd64-wow64.tar.xz':
        'f4b0b25f0814bbef17e272bca8bb689629540927802cfaef94675b9395233421',
}
MAX_DOWNLOAD = 512 << 20  # pinned Wine tar is about 98 MB


def sha256(path):
    h = hashlib.sha256()
    with open(path, 'rb') as f:
        for chunk in iter(lambda: f.read(1 << 20), b''):
            h.update(chunk)
    return h.hexdigest()


def download(url, dest):
    parsed = urllib.parse.urlparse(url)
    if parsed.scheme != 'https' or not parsed.hostname:
        sys.exit('URL unduhan harus https')
    name = os.path.basename(urllib.parse.unquote(parsed.path))
    if not name or name in ('.', '..'):
        sys.exit('nama berkas unduhan tidak valid')
    tar = os.path.join(dest, name)
    part = tar + '.part'
    os.makedirs(dest, exist_ok=True)
    print(f'unduh {url}')
    req = urllib.request.Request(url, headers={'User-Agent': 'winrun-lab'})
    done = 0
    with urllib.request.urlopen(req, timeout=60) as resp, \
            open(part, 'wb') as out:
        while True:
            chunk = resp.read(1 << 20)
            if not chunk:
                break
            done += len(chunk)
            if done > MAX_DOWNLOAD:
                out.close()
                os.unlink(part)
                sys.exit('unduhan melebihi batas 512 MB. Berhenti.')
            out.write(chunk)
    os.replace(part, tar)
    return tar


def safe_members(tf, dest):
    """Reject members that escape dest, links that escape, and devices."""
    dest_real = os.path.realpath(dest)
    members = []
    for m in tf.getmembers():
        target = os.path.realpath(os.path.join(dest, m.name))
        if os.path.commonpath([target, dest_real]) != dest_real:
            sys.exit(f'jalur berbahaya di arsip: {m.name}')
        if m.isdev() or m.isfifo():
            sys.exit(f'berkas perangkat di arsip: {m.name}')
        if m.issym() or m.islnk():
            if not m.linkname:
                sys.exit(f'tautan kosong di arsip: {m.name}')
            link = os.path.realpath(os.path.join(
                dest, os.path.dirname(m.name), m.linkname))
            if os.path.commonpath([link, dest_real]) != dest_real:
                sys.exit(f'tautan berbahaya di arsip: {m.name}')
        members.append(m)
    return members


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--tar', help='local tar.xz already downloaded')
    ap.add_argument('--url', help='official release download URL')
    ap.add_argument('--sha256', help='expected SHA-256, mandatory for '
                                     'unknown files')
    ap.add_argument('--dest', required=True, help='extraction folder')
    a = ap.parse_args()

    tar = a.tar
    if a.url:
        tar = download(a.url, a.dest)
    if not tar or not os.path.isfile(tar):
        sys.exit('berkas tar tidak ada')

    expected = (a.sha256 or KNOWN.get(os.path.basename(tar)) or '').lower()
    if not expected:
        sys.exit('SHA-256 wajib untuk berkas yang belum dikenal')
    actual = sha256(tar)
    if actual != expected:
        sys.exit(f'hash tidak cocok: {actual} != {expected}. Berhenti.')
    print(f'hash cocok: {actual}')

    os.makedirs(a.dest, exist_ok=True)
    with tarfile.open(tar) as tf:
        members = safe_members(tf, a.dest)
        try:
            tf.extractall(a.dest, members=members, filter='data')
        except TypeError:  # Python without extraction filters
            tf.extractall(a.dest, members=members)
    wine = None
    for base, dirs, files in os.walk(a.dest):
        if 'wine' in files and base.endswith('bin'):
            candidate = os.path.join(base, 'wine')
            if os.access(candidate, os.X_OK):
                wine = candidate
                break
    if not wine:
        sys.exit('binary wine tidak ditemukan sesudah ekstrak')
    r = subprocess.run([wine, '--version'], capture_output=True, text=True,
                       timeout=60)
    if r.returncode != 0:
        sys.exit(f'wine --version gagal ({r.returncode}): '
                 f'{(r.stdout + r.stderr).strip()[:200]}')
    print(f'wine siap: {wine} :: {r.stdout.strip() or r.stderr.strip()}')


if __name__ == '__main__':
    main()
