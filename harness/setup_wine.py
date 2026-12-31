#!/usr/bin/env python3
"""Set up portable Wine from an official source with hash verification.

Proven build on this VM: Kron4ek Wine builds, wine-12.0-rc2-amd64-wow64,
tar SHA-256 f4b0b25f0814bbef17e272bca8bb689629540927802cfaef94675b9395233421.
Download only from the official release page of the chosen build project.
A hash mismatch stops the setup. Nothing is extracted before verification.
"""
import argparse, hashlib, os, subprocess, sys, tarfile, urllib.request

KNOWN = {
    'wine-12.0-rc2-amd64-wow64.tar.xz':
        'f4b0b25f0814bbef17e272bca8bb689629540927802cfaef94675b9395233421',
}


def sha256(path):
    h = hashlib.sha256()
    with open(path, 'rb') as f:
        for chunk in iter(lambda: f.read(1 << 20), b''):
            h.update(chunk)
    return h.hexdigest()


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
        tar = os.path.join(a.dest, os.path.basename(a.url))
        os.makedirs(a.dest, exist_ok=True)
        print(f'unduh {a.url}')
        urllib.request.urlretrieve(a.url, tar)
    if not tar or not os.path.exists(tar):
        sys.exit('berkas tar tidak ada')

    expected = a.sha256 or KNOWN.get(os.path.basename(tar))
    if not expected:
        sys.exit('SHA-256 wajib untuk berkas yang belum dikenal')
    actual = sha256(tar)
    if actual != expected:
        sys.exit(f'hash tidak cocok: {actual} != {expected}. Berhenti.')
    print(f'hash cocok: {actual}')

    os.makedirs(a.dest, exist_ok=True)
    with tarfile.open(tar) as tf:
        members = tf.getmembers()
        for m in members:  # block path traversal outside dest
            target = os.path.realpath(os.path.join(a.dest, m.name))
            if not target.startswith(os.path.realpath(a.dest)):
                sys.exit(f'jalur berbahaya di arsip: {m.name}')
        tf.extractall(a.dest)
    wine = None
    for base, dirs, files in os.walk(a.dest):
        if 'wine' in files and base.endswith('bin'):
            wine = os.path.join(base, 'wine')
            break
    if not wine:
        sys.exit('binary wine tidak ditemukan sesudah ekstrak')
    r = subprocess.run([wine, '--version'], capture_output=True, text=True,
                       timeout=60)
    print(f'wine siap: {wine} :: {r.stdout.strip() or r.stderr.strip()}')


if __name__ == '__main__':
    main()
