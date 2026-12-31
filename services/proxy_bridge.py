#!/usr/bin/env python3
"""Jembatan proxy lokal tanpa auth untuk Wine WinHttp.
Meneruskan CONNECT ke proxy upstream proxy memakai kredensial dari env.
Kredensial tidak dicetak dan tidak ditulis ke berkas."""
import os, socket, threading, base64
from urllib.parse import urlparse

up = urlparse(os.environ.get('https_proxy') or os.environ.get('HTTPS_PROXY'))
AUTH = None
if up.username:
    AUTH = base64.b64encode(f"{up.username}:{up.password or ''}".encode()).decode()

def pipe(a, b):
    try:
        while True:
            d = a.recv(65536)
            if not d: break
            b.sendall(d)
    except OSError:
        pass
    finally:
        try: b.shutdown(socket.SHUT_WR)
        except OSError: pass

def handle(client):
    try:
        req = b''
        while b'\r\n\r\n' not in req and len(req) < 65536:
            d = client.recv(4096)
            if not d: return
            req += d
        lines = req.split(b'\r\n')
        method, target = lines[0].split(b' ')[:2]
        if target.endswith(b'/proxy.pac'):
            body = b'function FindProxyForURL(url, host) { return "PROXY 127.0.0.1:18080"; }'
            client.sendall(b'HTTP/1.1 200 OK\r\nContent-Type: application/x-ns-proxy-autoconfig\r\nContent-Length: '
                           + str(len(body)).encode() + b'\r\n\r\n' + body)
            return
        upstream = socket.create_connection((up.hostname, up.port), timeout=15)
        if method == b'CONNECT':
            head = b'CONNECT ' + target + b' HTTP/1.1\r\nHost: ' + target + b'\r\n'
            if AUTH: head += b'Proxy-Authorization: Basic ' + AUTH.encode() + b'\r\n'
            head += b'\r\n'
            upstream.sendall(head)
            resp = b''
            while b'\r\n\r\n' not in resp:
                d = upstream.recv(4096)
                if not d: break
                resp += d
            client.sendall(resp)
            if b' 200' not in resp.split(b'\r\n')[0]:
                return
        else:
            head_lines = [lines[0]]
            for ln in lines[1:]:
                if ln.lower().startswith(b'proxy-'): continue
                head_lines.append(ln)
            if AUTH:
                head_lines.insert(1, b'Proxy-Authorization: Basic ' + AUTH.encode())
            upstream.sendall(b'\r\n'.join(head_lines))
        t = threading.Thread(target=pipe, args=(client, upstream), daemon=True)
        t.start(); pipe(upstream, client)
    except OSError:
        pass
    finally:
        try: client.close()
        except OSError: pass

srv = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
srv.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
srv.bind(('127.0.0.1', 18080)); srv.listen(50)
print('proxy bridge 127.0.0.1:18080', flush=True)
while True:
    c, _ = srv.accept()
    threading.Thread(target=handle, args=(c,), daemon=True).start()
