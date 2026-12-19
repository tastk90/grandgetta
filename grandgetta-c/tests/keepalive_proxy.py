#!/usr/bin/env python3
# Front proxy emulating Apache/FPM: keepalive + chunked downlink.
# Client -> :18183 (this) -> php -S :18181 (Connection: close backend)
import socket, threading, sys, time
LISTEN=18183; BACKEND=18181
def read_until(sock, marker, buf=b''):
    while marker not in buf:
        ch=sock.recv(65536)
        if not ch: return buf, True
        buf+=ch
    return buf, False
def handle(c):
    try:
        c.settimeout(120)
        buf=b''
        while True:  # keepalive loop
            buf,eof=read_until(c,b'\r\n\r\n',buf)
            if eof and not buf: return
            head,_,rest=buf.partition(b'\r\n\r\n')
            lines=head.split(b'\r\n')
            cl=0
            for l in lines[1:]:
                if l.lower().startswith(b'content-length:'): cl=int(l.split(b':')[1])
            body=rest
            while len(body)<cl:
                ch=c.recv(262144)
                if not ch: return
                body+=ch
            buf=body[cl:]; body=body[:cl]
            print(f'{time.time():.3f} REQ {lines[0].decode(errors="replace")} cl={cl}',flush=True)
            b=socket.create_connection(('127.0.0.1',BACKEND),timeout=10)
            b.sendall(head+b'\r\nConnection: close\r\n\r\n'+body)
            # read backend response headers
            rbuf,eof=read_until(b,b'\r\n\r\n')
            rhead,_,rbody=rbuf.partition(b'\r\n\r\n')
            rlines=rhead.split(b'\r\n')
            rcl=None
            for l in rlines[1:]:
                if l.lower().startswith(b'content-length:'): rcl=int(l.split(b':')[1])
            out=[rlines[0]]
            for l in rlines[1:]:
                ll=l.lower()
                if ll.startswith(b'connection:') or ll.startswith(b'content-length:') or ll.startswith(b'host:'):
                    continue
                out.append(l)
            if rcl is not None:
                while len(rbody)<rcl:
                    ch=b.recv(262144)
                    if not ch: break
                    rbody+=ch
                out.append(b'Content-Length: %d'%rcl)
                c.sendall(b'\r\n'.join(out)+b'\r\n\r\n'+rbody[:rcl])
            else:
                out.append(b'Transfer-Encoding: chunked')
                c.sendall(b'\r\n'.join(out)+b'\r\n\r\n')
                data=rbody
                while True:
                    if data:
                        c.sendall(b'%x\r\n'%len(data)+data+b'\r\n')
                    ch=b.recv(262144)
                    if not ch: break
                    data=ch
                c.sendall(b'0\r\n\r\n')
            print(f'{time.time():.3f} RESP {rlines[0].decode(errors="replace")} rcl={rcl}',flush=True)
            b.close()
            if any(l.lower()==b'connection: close' for l in lines[1:]):
                return
    except Exception as e:
        print('proxy err',e,flush=True)
    finally:
        try: c.close()
        except Exception: pass
srv=socket.socket(); srv.setsockopt(socket.SOL_SOCKET,socket.SO_REUSEADDR,1)
srv.bind(('127.0.0.1',LISTEN)); srv.listen(100)
print('proxy listening',LISTEN,flush=True)
while True:
    c,_=srv.accept()
    threading.Thread(target=handle,args=(c,),daemon=True).start()
