"""Module E prototype: subscription aggregator (experiment only).

Secure import/parse/dedup/validate/convert/export for common link formats:
vless://, vmess:// (base64 JSON), trojan://, ss:// (SIP002 + legacy), and
base64-encoded subscription blobs containing those links.

Design rules:
- Bounded memory: streaming, chunk/line based. Caps on total input bytes,
  line length, node count, and retained error samples. Oversized lines are
  discarded up to the next newline, never buffered whole.
- Malformed input never crashes the parser: bad lines are counted (with a
  bounded, redacted sample list) and skipped.
- No network calls, no fetching of subscription URLs: callers hand bytes in.
- Credentials are redacted in public dicts / error samples; they appear
  only in explicit export output (that is the point of an export).
- Synthetic/fake data only in tests and examples.
"""
from __future__ import annotations

import base64
import binascii
import hashlib
import json
import re
from dataclasses import dataclass, field
from typing import Iterable, Iterator, Optional
from urllib.parse import parse_qsl, quote, unquote, urlencode, urlparse
import uuid as _uuid

MAX_LINE_BYTES = 8192
_HOST_RE = re.compile(r"^[A-Za-z0-9._\-:]+$")
_METHOD_RE = re.compile(r"^[a-z0-9][a-z0-9\-]{1,63}$")
_B64_CHARS = set("ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz"
                 "0123456789+/=_-")


@dataclass(frozen=True)
class Limits:
    max_total_bytes: int = 8 * 1024 * 1024
    max_line_bytes: int = MAX_LINE_BYTES
    max_nodes: int = 20000
    max_error_samples: int = 20


@dataclass
class ParseStats:
    bytes_seen: int = 0
    lines_seen: int = 0
    parsed: int = 0
    duplicates: int = 0
    errors: int = 0
    oversized_lines: int = 0
    truncated: bool = False       # a cap stopped parsing early
    error_samples: list = field(default_factory=list)  # bounded + redacted


def _redact_sample(text: str) -> str:
    text = re.sub(r"://([^:/@\s]+)(:[^@/\s]*)?@", r"://<redacted>@", text)
    return text[:80]


def _b64decode_bounded(data: str, max_out: int = 65536) -> bytes:
    """Decode std/urlsafe base64 with optional padding; reject junk."""
    cleaned = "".join(data.split()).replace("-", "+").replace("_", "/")
    if not cleaned or len(cleaned) > max_out * 2:
        raise ValueError("base64 payload empty/oversized")
    cleaned += "=" * (-len(cleaned) % 4)
    try:
        out = base64.b64decode(cleaned, validate=True)
    except (binascii.Error, ValueError):
        raise ValueError("invalid base64") from None
    if len(out) > max_out:
        raise ValueError("decoded payload oversized")
    return out


def _validate_host_port(host: Optional[str], port) -> "tuple[str, int]":
    host = (host or "").strip()
    if not host or len(host) > 253 or not _HOST_RE.match(host):
        raise ValueError("invalid host")
    try:
        port = int(port)
    except (TypeError, ValueError):
        raise ValueError("invalid port") from None
    if not (1 <= port <= 65535):
        raise ValueError("port out of range")
    return host, port


@dataclass
class Node:
    protocol: str                 # vless | vmess | trojan | ss
    host: str
    port: int
    credential: str = field(default="", repr=False)  # uuid/password
    method: str = ""              # ss cipher method
    name: str = ""
    params: dict = field(default_factory=dict)   # query params (vless/trojan/ss)
    extra: dict = field(default_factory=dict)    # vmess JSON extras

    @property
    def fingerprint(self) -> str:
        canonical = json.dumps(
            [self.protocol, self.host.lower(), self.port, self.credential,
             self.method, sorted(self.params.items()),
             sorted((k, str(v)) for k, v in self.extra.items())],
            separators=(",", ":"))
        return hashlib.sha256(canonical.encode()).hexdigest()

    def to_public_dict(self) -> dict:
        return {"protocol": self.protocol, "host": self.host,
                "port": self.port, "method": self.method,
                "name": self.name[:128],
                "credential": "<redacted>" if self.credential else "",
                "params": dict(self.params),
                "fingerprint": self.fingerprint[:16]}


# ------------------------------------------------------------ link parsers

def _parse_vless(parsed) -> Node:
    cred = unquote(parsed.username or "")
    _uuid.UUID(cred)  # raises ValueError on malformed uuid
    host, port = _validate_host_port(parsed.hostname, _safe_port(parsed))
    return Node("vless", host, port, credential=cred,
                name=unquote(parsed.fragment or ""),
                params=dict(parse_qsl(parsed.query, keep_blank_values=True)))


def _parse_trojan(parsed) -> Node:
    cred = unquote(parsed.username or "")
    if not cred or len(cred) > 512:
        raise ValueError("missing/oversized trojan credential")
    host, port = _validate_host_port(parsed.hostname, _safe_port(parsed))
    return Node("trojan", host, port, credential=cred,
                name=unquote(parsed.fragment or ""),
                params=dict(parse_qsl(parsed.query, keep_blank_values=True)))


def _safe_port(parsed):
    try:
        return parsed.port
    except ValueError:
        raise ValueError("invalid port") from None


def _ss_node(method: str, password: str, host, port, name, params) -> Node:
    method = method.strip().lower()
    if not _METHOD_RE.match(method):
        raise ValueError("invalid ss method")
    if not password or len(password) > 512:
        raise ValueError("missing/oversized ss credential")
    host, port = _validate_host_port(host, port)
    return Node("ss", host, port, credential=password, method=method,
                name=name, params=params)


def _parse_ss(parsed, raw: str) -> Node:
    name = unquote(parsed.fragment or "")
    params = dict(parse_qsl(parsed.query, keep_blank_values=True))
    if "@" in parsed.netloc:  # SIP002: userinfo@host:port
        if parsed.password is not None:  # plain method:password userinfo
            method, password = unquote(parsed.username or ""), \
                unquote(parsed.password)
        else:  # base64(method:password) userinfo
            decoded = _b64decode_bounded(
                unquote(parsed.username or "")).decode("utf-8", "strict")
            method, sep, password = decoded.partition(":")
            if not sep:
                raise ValueError("ss userinfo missing method separator")
        return _ss_node(method, password, parsed.hostname,
                        _safe_port(parsed), name, params)
    # Legacy: ss://base64(method:password@host:port)
    blob = raw[len("ss://"):].split("#", 1)[0].split("?", 1)[0]
    decoded = _b64decode_bounded(blob).decode("utf-8", "strict")
    userinfo, sep, hostport = decoded.rpartition("@")
    method, sep2, password = userinfo.partition(":")
    host, sep3, port = hostport.rpartition(":")
    if not (sep and sep2 and sep3):
        raise ValueError("malformed legacy ss link")
    return _ss_node(method, password, host.strip("[]"), port, name, params)


def _parse_vmess(raw: str) -> Node:
    blob = raw[len("vmess://"):].split("#", 1)[0]
    payload = _b64decode_bounded(blob)
    try:
        obj = json.loads(payload.decode("utf-8", "strict"))
    except (ValueError, UnicodeDecodeError):
        raise ValueError("vmess payload is not valid JSON") from None
    if not isinstance(obj, dict) or len(obj) > 64:
        raise ValueError("vmess payload must be a bounded JSON object")
    cred = str(obj.get("id", ""))
    _uuid.UUID(cred)
    host, port = _validate_host_port(str(obj.get("add", "")), obj.get("port"))
    extra = {str(k): v for k, v in obj.items()
             if k not in ("add", "port", "id", "ps")
             and isinstance(v, (str, int, float, bool))}
    return Node("vmess", host, port, credential=cred,
                name=str(obj.get("ps", ""))[:128], extra=extra)


def parse_link(line: str) -> Node:
    """Parse one link. Raises ValueError on anything malformed."""
    raw = (line or "").strip()
    if not raw or len(raw) > MAX_LINE_BYTES or "\x00" in raw:
        raise ValueError("empty/oversized/NUL-containing line")
    scheme = raw.split("://", 1)[0].lower() if "://" in raw else ""
    if scheme == "vmess":
        return _parse_vmess(raw)
    if scheme not in ("vless", "trojan", "ss"):
        raise ValueError(f"unsupported scheme: {scheme[:16]!r}")
    parsed = urlparse(raw)
    if scheme == "vless":
        return _parse_vless(parsed)
    if scheme == "trojan":
        return _parse_trojan(parsed)
    return _parse_ss(parsed, raw)


# ------------------------------------------------------------ export

def _host_for_url(host: str) -> str:
    return f"[{host}]" if ":" in host else host


def node_to_link(node: Node) -> str:
    """Serialize back to a share link (contains the credential by design)."""
    name = quote(node.name, safe="")
    suffix = f"#{name}" if name else ""
    query = f"?{urlencode(node.params)}" if node.params else ""
    host = _host_for_url(node.host)
    if node.protocol == "vless":
        return f"vless://{node.credential}@{host}:{node.port}{query}{suffix}"
    if node.protocol == "trojan":
        cred = quote(node.credential, safe="")
        return f"trojan://{cred}@{host}:{node.port}{query}{suffix}"
    if node.protocol == "ss":
        userinfo = base64.urlsafe_b64encode(
            f"{node.method}:{node.credential}".encode()).decode().rstrip("=")
        return f"ss://{userinfo}@{host}:{node.port}{query}{suffix}"
    if node.protocol == "vmess":
        obj = {"v": "2", "ps": node.name, "add": node.host,
               "port": str(node.port), "id": node.credential, **node.extra}
        blob = base64.b64encode(
            json.dumps(obj, separators=(",", ":")).encode()).decode()
        return f"vmess://{blob}"
    raise ValueError(f"unknown protocol {node.protocol!r}")


def export_links(nodes: Iterable[Node]) -> str:
    return "\n".join(node_to_link(n) for n in nodes)


def export_subscription_b64(nodes: Iterable[Node]) -> str:
    return base64.b64encode(export_links(nodes).encode()).decode()


# ------------------------------------------------------------ streaming

def _iter_lines(chunks: Iterable[bytes], limits: Limits, stats: ParseStats,
                count_total: bool) -> Iterator[bytes]:
    """Yield lines from byte chunks with bounded buffering.

    A line longer than max_line_bytes is counted as oversized and discarded
    up to its newline; the buffer never grows past the cap (+1 chunk)."""
    buf = bytearray()
    discarding = False
    for chunk in chunks:
        if not chunk:
            continue
        if count_total:
            stats.bytes_seen += len(chunk)
            if stats.bytes_seen > limits.max_total_bytes:
                stats.truncated = True
                return
        start = 0
        while True:
            nl = chunk.find(b"\n", start)
            segment = chunk[start:] if nl == -1 else chunk[start:nl]
            if discarding:
                if nl == -1:
                    break
                discarding = False
            elif len(buf) + len(segment) > limits.max_line_bytes:
                stats.oversized_lines += 1
                stats.errors += 1
                buf.clear()
                if nl == -1:
                    discarding = True
                    break
            else:
                buf += segment
                if nl != -1:
                    yield bytes(buf)
                    buf.clear()
            if nl == -1:
                break
            start = nl + 1
    if buf and not discarding:
        yield bytes(buf)


def _iter_b64_decoded(chunks: Iterable[bytes], limits: Limits,
                      stats: ParseStats) -> Iterator[bytes]:
    """Incrementally decode a base64 subscription stream (bounded buffer).

    Invalid characters are counted as errors and skipped; decoding stops
    cleanly at padding. Decoded output is additionally capped."""
    pending = ""
    decoded_total = 0
    ended = False
    for chunk in chunks:
        if ended:
            stats.bytes_seen += len(chunk)
            continue
        stats.bytes_seen += len(chunk)
        if stats.bytes_seen > limits.max_total_bytes:
            stats.truncated = True
            return
        text = chunk.decode("ascii", "ignore")
        kept = []
        for ch in text:
            if ch in _B64_CHARS:
                kept.append(ch)
            elif ch not in " \t\r\n":
                stats.errors += 1
        pending += "".join(kept)
        # Decode complete quanta, holding back a tail that may contain
        # padding split across chunks.
        cut = len(pending) - (len(pending) % 4)
        if "=" in pending:
            cut = min(len(pending), (pending.index("=") // 4 + 1) * 4)
            ended = True
        if cut:
            block, pending = pending[:cut], pending[cut:]
            try:
                out = _b64decode_bounded(block,
                                         max_out=limits.max_total_bytes)
            except ValueError:
                stats.errors += 1
                continue
            decoded_total += len(out)
            if decoded_total > limits.max_total_bytes:
                stats.truncated = True
                return
            yield out
    if pending:  # final partial quantum (padding may be omitted)
        try:
            yield _b64decode_bounded(pending, max_out=limits.max_total_bytes)
        except ValueError:
            stats.errors += 1


def _looks_like_b64_subscription(head: bytes) -> bool:
    """True only if head is base64 that decodes to link text ('://')."""
    text = head[:4096].decode("ascii", "ignore")
    chars = [c for c in text if c in _B64_CHARS]
    if len(chars) < 16 or len(chars) < len(text.strip()) * 0.9:
        return False
    block = "".join(chars)
    block = block[:len(block) - (len(block) % 4)]
    try:
        decoded = _b64decode_bounded(block)
    except ValueError:
        return False
    return b"://" in decoded


def iter_nodes(chunks: Iterable[bytes], limits: Limits = Limits(),
               stats: Optional[ParseStats] = None,
               dedup: bool = True) -> Iterator[Node]:
    """Stream-parse a subscription (plain links or base64 blob).

    Format detection: plain if '://' appears in the peeked head; base64
    only if the head actually base64-decodes to text containing '://'
    (so a huge/garbage first line cannot masquerade as a base64 blob and
    swallow the valid links after it). Memory is bounded by the limits
    plus the dedup fingerprint set (<= max_nodes hashes)."""
    if stats is None:
        stats = ParseStats()
    iterator = iter(chunks)
    # Peek: buffer until first newline / line cap / EOF to decide format.
    head = bytearray()
    buffered: list = []
    for chunk in iterator:
        buffered.append(chunk)
        head += chunk
        if b"\n" in head or len(head) > limits.max_line_bytes:
            break
    is_plain = b"://" in head or not _looks_like_b64_subscription(bytes(head))

    def replay() -> Iterator[bytes]:
        yield from buffered
        yield from iterator

    if is_plain:
        lines = _iter_lines(replay(), limits, stats, count_total=True)
    else:
        decoded = _iter_b64_decoded(replay(), limits, stats)
        lines = _iter_lines(decoded, limits, stats, count_total=False)

    seen: set = set()
    for raw_line in lines:
        stats.lines_seen += 1
        line = raw_line.strip().rstrip(b"\r")
        if not line:
            continue
        try:
            if b"\x00" in line:
                raise ValueError("NUL byte in line")
            node = parse_link(line.decode("utf-8", "strict"))
        except (ValueError, UnicodeDecodeError) as exc:
            stats.errors += 1
            if len(stats.error_samples) < limits.max_error_samples:
                sample = line.decode("utf-8", "replace")
                stats.error_samples.append(
                    f"{_redact_sample(sample)} ({exc})"[:120])
            continue
        if dedup:
            fp = node.fingerprint
            if fp in seen:
                stats.duplicates += 1
                continue
            seen.add(fp)
        stats.parsed += 1
        yield node
        if stats.parsed >= limits.max_nodes:
            stats.truncated = True
            return


def parse_subscription(data: bytes, limits: Limits = Limits(),
                       chunk_size: int = 65536):
    """Convenience collector: returns (nodes, stats)."""
    stats = ParseStats()
    chunks = (data[i:i + chunk_size]
              for i in range(0, max(len(data), 1), chunk_size))
    nodes = list(iter_nodes(chunks, limits, stats))
    return nodes, stats
