#!/usr/bin/env python3
"""Jembatan proxy lokal tanpa auth untuk Wine WinHttp.
Meneruskan CONNECT ke proxy upstream memakai kredensial dari env.
Kredensial tidak dicetak dan tidak ditulis ke berkas."""
import base64
import os
import re
import socket
import sys
import threading
from urllib.parse import unquote, urlparse

PORT = 18080
MAX_HEAD = 65536
MAX_CLIENTS = 32
_slots = threading.BoundedSemaphore(MAX_CLIENTS)

_raw = os.environ.get('https_proxy') or os.environ.get('HTTPS_PROXY') or ''
up = urlparse(_raw)
if not up.hostname or not up.port:
    print('proxy bridge: https_proxy upstream tidak ada atau tidak valid',
          file=sys.stderr)
    sys.exit(1)
AUTH = None
if up.username:
    cred = f"{unquote(up.username)}:{unquote(up.password or '')}"
    AUTH = base64.b64encode(cred.encode()).decode()


def pipe(a, b):
    try:
        while True:
            d = a.recv(16384)
            if not d:
                break
            b.sendall(d)
    except OSError:
        pass
    finally:
        try:
            b.shutdown(socket.SHUT_WR)
        except OSError:
            pass


def read_head(sock):
    """Read one HTTP head, capped. Returns bytes or None."""
    req = b''
    while b'\r\n\r\n' not in req:
        if len(req) >= MAX_HEAD:
            return None
        d = sock.recv(4096)
        if not d:
            return None
        req += d
    return req


def handle(client):
    upstream = None
    try:
        client.settimeout(30)
        req = read_head(client)
        if req is None:
            return
        lines = req.split(b'\r\n')
        parts = lines[0].split(b' ')
        if len(parts) != 3 or parts[2] not in (b'HTTP/1.0', b'HTTP/1.1'):
            return
        method, target = parts[0], parts[1]
        if not re.fullmatch(rb'[A-Z]+', method) or not target:
            return
        if target.endswith(b'/proxy.pac'):
            body = (b'function FindProxyForURL(url, host) '
                    b'{ return "PROXY 127.0.0.1:' + str(PORT).encode()
                    + b'"; }')
            client.sendall(
                b'HTTP/1.1 200 OK\r\n'
                b'Content-Type: application/x-ns-proxy-autoconfig\r\n'
                b'Content-Length: ' + str(len(body)).encode()
                + b'\r\n\r\n' + body)
            return
        upstream = socket.create_connection((up.hostname, up.port),
                                            timeout=15)
        upstream.settimeout(30)
        if method == b'CONNECT':
            if not re.fullmatch(rb'([A-Za-z0-9._-]+|\[[0-9A-Fa-f:]+\]):\d{1,5}', target):
                return
            head = b'CONNECT ' + target + b' HTTP/1.1\r\nHost: ' + target \
                + b'\r\n'
            if AUTH:
                head += b'Proxy-Authorization: Basic ' + AUTH.encode() \
                    + b'\r\n'
            head += b'\r\n'
            upstream.sendall(head)
            resp = read_head(upstream)
            if resp is None:
                return
            client.sendall(resp)
            if b' 200' not in resp.split(b'\r\n')[0]:
                return
            # Bytes past the head belong to the tunnel already.
            extra = req.split(b'\r\n\r\n', 1)[1]
            if extra:
                upstream.sendall(extra)
            extra = resp.split(b'\r\n\r\n', 1)[1]
            if extra:
                client.sendall(extra)
        else:
            head_lines = [lines[0]]
            for ln in lines[1:]:
                if ln.lower().startswith(b'proxy-'):
                    continue
                head_lines.append(ln)
            if AUTH:
                head_lines.insert(
                    1, b'Proxy-Authorization: Basic ' + AUTH.encode())
            upstream.sendall(b'\r\n'.join(head_lines))
        client.settimeout(300)
        upstream.settimeout(300)
        t = threading.Thread(target=pipe, args=(client, upstream),
                             daemon=True)
        t.start()
        pipe(upstream, client)
        t.join(timeout=5)
    except OSError:
        pass
    finally:
        for sock in (client, upstream):
            if sock is not None:
                try:
                    sock.close()
                except OSError:
                    pass
        _slots.release()


def main():
    srv = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
    srv.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    srv.bind(('127.0.0.1', PORT))
    srv.listen(50)
    print(f'proxy bridge 127.0.0.1:{PORT}', flush=True)
    while True:
        c, _ = srv.accept()
        if not _slots.acquire(blocking=False):
            c.close()  # cap threads and RAM on small machines
            continue
        threading.Thread(target=handle, args=(c,), daemon=True).start()


if __name__ == '__main__':
    main()
