"""Module C prototype: Proxy Hub (experiment only, not production core).

Data model + parsers for Telegram MTProto proxies, user-provided endpoints,
and imported subscription sources. Health checks are mock-only in this
prototype: no network calls are made anywhere in this module.

Safety rules baked into the design:
- Public/imported sources are NEVER silently trusted. Every endpoint and
  subscription source starts QUARANTINED; promotion to TRUSTED requires an
  explicit ``trust(..., confirm=True)`` call by the user/operator.
- Credentials (MTProto secret, passwords, subscription tokens) are redacted
  in reprs, public dicts, and log lines. See ``redact_text`` and the tests.
- Only synthetic/fake placeholders appear in examples and tests.
"""
from __future__ import annotations

import hashlib
import re
from dataclasses import dataclass, field
from datetime import datetime, timedelta, timezone
from enum import Enum
from typing import Callable, Iterable, Optional
from urllib.parse import parse_qs, unquote, urlparse

MAX_HOST_LEN = 253
MAX_LABEL_LEN = 128
MAX_SECRET_LEN = 512
_HOST_RE = re.compile(r"^[A-Za-z0-9._\-:\[\]]+$")


class TrustState(Enum):
    QUARANTINED = "quarantined"  # default for anything imported/public
    TRUSTED = "trusted"          # only via explicit confirmation
    BLOCKED = "blocked"


class EndpointKind(Enum):
    MTPROTO = "mtproto"
    USER = "user"
    SUBSCRIPTION = "subscription"


class HealthStatus(Enum):
    HEALTHY = "healthy"
    UNHEALTHY = "unhealthy"
    UNKNOWN = "unknown"
    EXPIRED = "expired"
    QUARANTINED = "quarantined"  # not checked: trust gate refused


def _now() -> datetime:
    return datetime.now(timezone.utc)


def _validate_host(host: str) -> str:
    host = (host or "").strip()
    if not host or len(host) > MAX_HOST_LEN or not _HOST_RE.match(host):
        raise ValueError("invalid host")
    return host


def _validate_port(port: int) -> int:
    if not isinstance(port, int) or not (1 <= port <= 65535):
        raise ValueError("invalid port")
    return port


def redact_text(text: str, secrets: Iterable[str] = ()) -> str:
    """Remove known secret values and common credential patterns from text."""
    out = text or ""
    for secret in secrets:
        if secret:
            out = out.replace(secret, "<redacted>")
            out = out.replace(_urlquote(secret), "<redacted>")
    # Pattern-based sweep for credentials we were not handed explicitly.
    out = re.sub(r"(?i)(secret|password|passwd|token|api[_-]?key)=[^&\s\"']+",
                 r"\1=<redacted>", out)
    out = re.sub(r"://([^:/@\s]+):([^@/\s]+)@", r"://\1:<redacted>@", out)
    return out


def _urlquote(value: str) -> str:
    from urllib.parse import quote
    return quote(value, safe="")


@dataclass
class ProxyEndpoint:
    kind: EndpointKind
    host: str
    port: int
    scheme: str = "mtproto"
    label: str = ""
    username: str = ""
    # Credential material: never shown in repr/public output.
    credential: str = field(default="", repr=False)
    source: str = "user"  # e.g. "user", "public-list", subscription name
    trust: TrustState = TrustState.QUARANTINED
    created_at: datetime = field(default_factory=_now)
    expires_at: Optional[datetime] = None
    duplicate_count: int = 0

    def __post_init__(self) -> None:
        self.host = _validate_host(self.host)
        self.port = _validate_port(self.port)
        self.label = (self.label or "")[:MAX_LABEL_LEN]
        if len(self.credential) > MAX_SECRET_LEN:
            raise ValueError("credential too long")

    @property
    def fingerprint(self) -> str:
        """Stable dedup key. Hashes the credential; never exposes it."""
        raw = "|".join([self.kind.value, self.scheme.lower(),
                        self.host.lower(), str(self.port), self.username,
                        self.credential])
        return hashlib.sha256(raw.encode("utf-8")).hexdigest()

    def is_expired(self, now: Optional[datetime] = None) -> bool:
        return self.expires_at is not None and (now or _now()) >= self.expires_at

    def trust_explicitly(self, *, confirm: bool) -> None:
        if not confirm:
            raise PermissionError(
                "trusting an endpoint requires explicit confirm=True")
        self.trust = TrustState.TRUSTED

    def to_public_dict(self) -> dict:
        """Safe for logs/UI: credential replaced by a presence flag."""
        return {
            "kind": self.kind.value, "scheme": self.scheme,
            "host": self.host, "port": self.port, "label": self.label,
            "username": self.username, "source": self.source,
            "trust": self.trust.value,
            "has_credential": bool(self.credential),
            "credential": "<redacted>" if self.credential else "",
            "expires_at": self.expires_at.isoformat() if self.expires_at else None,
            "duplicate_count": self.duplicate_count,
            "fingerprint": self.fingerprint[:16],
        }

    def log_line(self) -> str:
        d = self.to_public_dict()
        return redact_text(
            f"endpoint kind={d['kind']} {d['scheme']}://{d['host']}:{d['port']} "
            f"trust={d['trust']} source={d['source']} label={d['label']!r}",
            secrets=[self.credential])


@dataclass
class SubscriptionSource:
    """An imported subscription URL. Token-bearing URLs stay redacted."""
    name: str
    url: str = field(repr=False)
    trust: TrustState = TrustState.QUARANTINED
    expires_at: Optional[datetime] = None

    def __post_init__(self) -> None:
        parsed = urlparse(self.url)
        if parsed.scheme != "https" or not parsed.hostname:
            raise ValueError("subscription source must be an https URL")
        _validate_host(parsed.hostname)

    @property
    def host(self) -> str:
        return urlparse(self.url).hostname or ""

    def trust_explicitly(self, *, confirm: bool) -> None:
        if not confirm:
            raise PermissionError(
                "trusting a subscription source requires explicit confirm=True")
        self.trust = TrustState.TRUSTED

    def is_expired(self, now: Optional[datetime] = None) -> bool:
        return self.expires_at is not None and (now or _now()) >= self.expires_at

    def to_public_dict(self) -> dict:
        # Path/query may carry a token: publish host only.
        return {"name": self.name, "host": self.host,
                "url": f"https://{self.host}/<redacted>",
                "trust": self.trust.value,
                "expires_at": self.expires_at.isoformat() if self.expires_at else None}


# ---------------------------------------------------------------- parsers

def parse_mtproto_link(link: str, *, source: str = "public-list",
                       expires_at: Optional[datetime] = None) -> ProxyEndpoint:
    """Parse tg://proxy?... or https://t.me/proxy?... links.

    Example (fake): tg://proxy?server=proxy.example.com&port=443&secret=<hex>
    Imported links default to QUARANTINED regardless of source.
    """
    parsed = urlparse((link or "").strip())
    ok = (parsed.scheme == "tg" and parsed.netloc == "proxy") or (
        parsed.scheme == "https" and parsed.hostname in ("t.me", "telegram.me")
        and parsed.path.rstrip("/") == "/proxy")
    if not ok:
        raise ValueError("not an MTProto proxy link")
    qs = parse_qs(parsed.query)
    server = (qs.get("server") or [""])[0]
    secret = (qs.get("secret") or [""])[0]
    try:
        port = int((qs.get("port") or [""])[0])
    except ValueError:
        raise ValueError("invalid port") from None
    if not secret or len(secret) > MAX_SECRET_LEN:
        raise ValueError("missing/oversized MTProto secret")
    return ProxyEndpoint(kind=EndpointKind.MTPROTO, scheme="mtproto",
                         host=server, port=port, credential=secret,
                         source=source, expires_at=expires_at)


_USER_SCHEMES = {"socks5", "socks5h", "http", "https", "vless", "trojan", "ss"}


def parse_user_endpoint(link: str, *,
                        expires_at: Optional[datetime] = None) -> ProxyEndpoint:
    """Parse a user-provided endpoint, e.g. socks5://user:<pass>@host:1080#label.

    Even user-provided endpoints start QUARANTINED in the hub model; the UI
    may auto-confirm trust for manual entry, but that must be explicit.
    """
    parsed = urlparse((link or "").strip())
    if parsed.scheme.lower() not in _USER_SCHEMES or not parsed.hostname:
        raise ValueError("unsupported user endpoint")
    if parsed.port is None:
        raise ValueError("user endpoint requires an explicit port")
    return ProxyEndpoint(
        kind=EndpointKind.USER, scheme=parsed.scheme.lower(),
        host=parsed.hostname, port=parsed.port,
        username=unquote(parsed.username or ""),
        credential=unquote(parsed.password or ""),
        label=unquote(parsed.fragment or ""), source="user",
        expires_at=expires_at)


def parse_subscription_source(name: str, url: str, *,
                              expires_at: Optional[datetime] = None
                              ) -> SubscriptionSource:
    return SubscriptionSource(name=name[:MAX_LABEL_LEN], url=url.strip(),
                              expires_at=expires_at)


# ---------------------------------------------------------------- hub

@dataclass
class HealthResult:
    fingerprint: str
    status: HealthStatus
    latency_ms: Optional[float] = None
    detail: str = ""


# A checker maps an endpoint to (reachable, latency_ms). Real checkers would
# do a bounded TCP/TLS probe; this prototype ships only a mock.
Checker = Callable[[ProxyEndpoint], "tuple[bool, Optional[float]]"]


class MockChecker:
    """Deterministic offline checker for tests/design validation."""

    def __init__(self, outcomes: Optional[dict] = None,
                 default: "tuple[bool, Optional[float]]" = (True, 42.0)):
        self.outcomes = outcomes or {}  # host -> (ok, latency_ms)
        self.default = default
        self.calls: list = []

    def __call__(self, endpoint: ProxyEndpoint):
        self.calls.append(endpoint.host)
        return self.outcomes.get(endpoint.host, self.default)


class ProxyHub:
    """In-memory, bounded hub. No background workers, no network."""

    def __init__(self, max_endpoints: int = 5000):
        self.max_endpoints = max_endpoints
        self._by_fingerprint: dict = {}
        self.sources: list = []

    def __len__(self) -> int:
        return len(self._by_fingerprint)

    def add(self, endpoint: ProxyEndpoint) -> "tuple[ProxyEndpoint, bool]":
        """Add endpoint; returns (stored, is_duplicate). Dedup by fingerprint
        (kind+scheme+host+port+username+credential-hash)."""
        existing = self._by_fingerprint.get(endpoint.fingerprint)
        if existing is not None:
            existing.duplicate_count += 1
            return existing, True
        if len(self._by_fingerprint) >= self.max_endpoints:
            raise OverflowError("proxy hub capacity reached")
        self._by_fingerprint[endpoint.fingerprint] = endpoint
        return endpoint, False

    def add_source(self, source: SubscriptionSource) -> SubscriptionSource:
        self.sources.append(source)
        return source

    def endpoints(self, *, trusted_only: bool = False) -> list:
        eps = list(self._by_fingerprint.values())
        if trusted_only:
            eps = [e for e in eps if e.trust is TrustState.TRUSTED]
        return eps

    def expired(self, now: Optional[datetime] = None) -> list:
        return [e for e in self.endpoints() if e.is_expired(now)]

    def expiring_within(self, window: timedelta,
                        now: Optional[datetime] = None) -> list:
        now = now or _now()
        return [e for e in self.endpoints()
                if e.expires_at and now <= e.expires_at <= now + window]

    def prune_expired(self, now: Optional[datetime] = None) -> int:
        dead = [fp for fp, e in self._by_fingerprint.items() if e.is_expired(now)]
        for fp in dead:
            del self._by_fingerprint[fp]
        return len(dead)

    def check_health(self, endpoint: ProxyEndpoint, checker: Checker,
                     *, now: Optional[datetime] = None) -> HealthResult:
        """Health/latency check design: trust gate first, expiry second,
        probe last. Quarantined endpoints are never probed or used."""
        fp = endpoint.fingerprint[:16]
        if endpoint.trust is not TrustState.TRUSTED:
            return HealthResult(fp, HealthStatus.QUARANTINED,
                                detail="not trusted; probe refused")
        if endpoint.is_expired(now):
            return HealthResult(fp, HealthStatus.EXPIRED, detail="expired")
        try:
            ok, latency = checker(endpoint)
        except Exception as exc:  # checker failure != endpoint failure proof
            return HealthResult(fp, HealthStatus.UNKNOWN,
                                detail=redact_text(str(exc),
                                                   [endpoint.credential]))
        if ok:
            return HealthResult(fp, HealthStatus.HEALTHY, latency_ms=latency)
        return HealthResult(fp, HealthStatus.UNHEALTHY, latency_ms=latency,
                            detail="probe failed")

    def check_all_trusted(self, checker: Checker,
                          now: Optional[datetime] = None) -> list:
        return [self.check_health(e, checker, now=now)
                for e in self.endpoints(trusted_only=True)]
