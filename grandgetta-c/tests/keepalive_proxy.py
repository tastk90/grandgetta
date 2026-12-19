#!/usr/bin/env python3
# Front proxy emulating Apache/FPM: keepalive + chunked downlink, and
# FPM-style dispatch across a pool of single-worker php -S backends.
#
# Why a pool: PHP's built-in server with PHP_CLI_SERVER_WORKERS accepts
# several connections into ONE worker's poll set but runs one script at
# a time, so an uplink POST can queue behind the long-lived downlink
# GET in the same worker and stall until a timeout kills it (observed
# 2026-12-19: one pid Accepted both connections, POST never started).
# Real Apache/LiteSpeed + FPM never does that: the web server accepts
# and dispatches each request to a FREE pool worker. This proxy models
# that: each backend serves one request at a time, requests go to an
# idle backend, and only queue when the whole pool is busy — exactly
# the shared-hosting worker-cap behaviour the engine documents.
# Client -> :18183 (this) -> php -S pool :18181.. (Connection: close)
import socket, threading, sys, time, os
LISTEN = 18183
BACKENDS = [int(p) for p in os.environ.get('GGC_BACKENDS', '18181').split(',') if p]
_busy = {p: 0 for p in BACKENDS}
_lock = threading.Lock()
_cond = threading.Condition(_lock)
def acquire_backend():
    with _cond:
        while True:
            idle = [p for p in BACKENDS if _busy[p] == 0]
            if idle:
                _busy[idle[0]] = 1
                return idle[0]
            _cond.wait(timeout=30)
def release_backend(p):
    with _cond:
        _busy[p] = 0
        _cond.notify_all()
def read_until(sock, marker, buf=b''):
    while marker not in buf:
        ch = sock.recv(65536)
        if not ch: return buf, True
        buf += ch
    return buf, False
def handle(c):
    try:
        c.settimeout(120)
        buf = b''
        while True:  # keepalive loop
            buf, eof = read_until(c, b'\r\n\r\n', buf)
            if eof and not buf: return
            head, _, rest = buf.partition(b'\r\n\r\n')
            lines = head.split(b'\r\n')
            cl = 0
            for l in lines[1:]:
                if l.lower().startswith(b'content-length:'): cl = int(l.split(b':')[1])
            body = rest
            while len(body) < cl:
                ch = c.recv(262144)
                if not ch: return
                body += ch
            buf = body[cl:]; body = body[:cl]
            print(f'{time.time():.3f} REQ {lines[0].decode(errors="replace")} cl={cl}', flush=True)
            backend = acquire_backend()
            try:
                b = socket.create_connection(('127.0.0.1', backend), timeout=10)
                b.sendall(head + b'\r\nConnection: close\r\n\r\n' + body)
                # read backend response headers
                rbuf, eof = read_until(b, b'\r\n\r\n')
                rhead, _, rbody = rbuf.partition(b'\r\n\r\n')
                rlines = rhead.split(b'\r\n')
                rcl = None
                for l in rlines[1:]:
                    if l.lower().startswith(b'content-length:'): rcl = int(l.split(b':')[1])
                out = [rlines[0]]
                for l in rlines[1:]:
                    ll = l.lower()
                    if ll.startswith(b'connection:') or ll.startswith(b'content-length:') or ll.startswith(b'host:'):
                        continue
                    out.append(l)
                if rcl is not None:
                    while len(rbody) < rcl:
                        ch = b.recv(262144)
                        if not ch: break
                        rbody += ch
                    out.append(b'Content-Length: %d' % rcl)
                    c.sendall(b'\r\n'.join(out) + b'\r\n\r\n' + rbody[:rcl])
                else:
                    out.append(b'Transfer-Encoding: chunked')
                    c.sendall(b'\r\n'.join(out) + b'\r\n\r\n')
                    data = rbody
                    while True:
                        if data:
                            c.sendall(b'%x\r\n' % len(data) + data + b'\r\n')
                        ch = b.recv(262144)
                        if not ch: break
                        data = ch
                    c.sendall(b'0\r\n\r\n')
                print(f'{time.time():.3f} RESP {rlines[0].decode(errors="replace")} rcl={rcl} backend={backend}', flush=True)
                b.close()
            finally:
                release_backend(backend)
            if any(l.lower() == b'connection: close' for l in lines[1:]):
                return
    except Exception as e:
        print('proxy err', e, flush=True)
    finally:
        try: c.close()
        except Exception: pass
srv = socket.socket(); srv.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
srv.bind(('127.0.0.1', LISTEN)); srv.listen(100)
print('proxy listening', LISTEN, 'backends', BACKENDS, flush=True)
while True:
    c, _ = srv.accept()
    threading.Thread(target=handle, args=(c,), daemon=True).start()
