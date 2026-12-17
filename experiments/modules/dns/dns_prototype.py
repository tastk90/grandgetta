"""Module D prototype: DNS profiles + staged local DNS testing design.

Experiment only. No network calls: every probe is an injected mock.

Honesty rule (also in README): DNS configuration alone does NOT bypass
network restrictions. A resolver answering queries says nothing about
whether TCP connections, TLS handshakes, or an actual proxy path work.
That is why the test design keeps four SEPARATE states and never collapses
them into a single "connected" boolean:

1. RESOLUTION          - the resolver returned an answer for a name.
2. TCP_CONNECTIVITY    - a TCP connection to the target:port succeeded.
3. TLS_VERIFICATION    - TLS handshake + certificate verification succeeded.
4. PROXY_CONNECTIVITY  - traffic actually flowed through the proxy path.

Only stage 4 passing may be reported as "proxy path works".
"""
from __future__ import annotations

import ipaddress
from dataclasses import dataclass, field
from enum import Enum
from typing import Callable, Optional
from urllib.parse import urlparse

DISCLAIMER = ("DNS alone does not bypass network restrictions: resolution "
              "success does not imply TCP, TLS, or proxy connectivity.")


class DnsMode(Enum):
    SYSTEM = "system"    # OS default resolver
    PLAIN = "plain"      # classic UDP/TCP 53 to listed servers
    DOH = "doh"          # DNS-over-HTTPS (RFC 8484)
    DOT = "dot"          # DNS-over-TLS (RFC 7858, port 853)


@dataclass(frozen=True)
class DnsProfile:
    name: str
    mode: DnsMode
    description: str
    servers: tuple = ()            # plain-mode server IPs / bootstrap IPs
    doh_url: str = ""              # https URL for DOH mode
    dot_hostname: str = ""         # TLS SNI/auth name for DOT mode
    dot_port: int = 853

    def __post_init__(self) -> None:
        if not self.name or not self.description:
            raise ValueError("profile needs name and description")
        for server in self.servers:
            ipaddress.ip_address(server)  # raises ValueError if not an IP
        if self.mode is DnsMode.PLAIN and not self.servers:
            raise ValueError("plain profile needs at least one server IP")
        if self.mode is DnsMode.DOH:
            parsed = urlparse(self.doh_url)
            if parsed.scheme != "https" or not parsed.hostname:
                raise ValueError("DoH profile needs an https doh_url")
        if self.mode is DnsMode.DOT:
            if not self.dot_hostname:
                raise ValueError("DoT profile needs dot_hostname for TLS auth")
            if not (1 <= self.dot_port <= 65535):
                raise ValueError("invalid DoT port")

    def to_dict(self) -> dict:
        return {"name": self.name, "mode": self.mode.value,
                "description": self.description,
                "servers": list(self.servers), "doh_url": self.doh_url,
                "dot_hostname": self.dot_hostname, "dot_port": self.dot_port,
                "disclaimer": DISCLAIMER}


# Example profiles only (well-known public resolver addresses as config
# data; this prototype never contacts them).
EXAMPLE_PROFILES = (
    DnsProfile("system", DnsMode.SYSTEM,
               "Use the operating system's configured resolver."),
    DnsProfile("plain-example", DnsMode.PLAIN,
               "Classic DNS to example public resolvers (unencrypted).",
               servers=("1.1.1.1", "8.8.8.8")),
    DnsProfile("doh-example", DnsMode.DOH,
               "DNS-over-HTTPS to an example provider endpoint.",
               doh_url="https://dns.example.com/dns-query",
               servers=("1.1.1.1",)),  # bootstrap IP for the DoH hostname
    DnsProfile("dot-example", DnsMode.DOT,
               "DNS-over-TLS to an example provider (port 853).",
               dot_hostname="dns.example.com", servers=("1.1.1.1",)),
)


# ------------------------------------------------------------ staged tests

class Stage(Enum):
    RESOLUTION = "resolution"
    TCP_CONNECTIVITY = "tcp_connectivity"
    TLS_VERIFICATION = "tls_verification"
    PROXY_CONNECTIVITY = "proxy_connectivity"


class StageStatus(Enum):
    PASS = "pass"
    FAIL = "fail"
    SKIPPED = "skipped"    # dependency failed, stage not attempted
    NOT_RUN = "not_run"


@dataclass
class StageResult:
    stage: Stage
    status: StageStatus = StageStatus.NOT_RUN
    latency_ms: Optional[float] = None
    detail: str = ""


@dataclass
class DnsTestReport:
    profile_name: str
    target_host: str
    results: dict = field(default_factory=dict)  # Stage -> StageResult

    def status(self, stage: Stage) -> StageStatus:
        result = self.results.get(stage)
        return result.status if result else StageStatus.NOT_RUN

    @property
    def resolution_ok(self) -> bool:
        return self.status(Stage.RESOLUTION) is StageStatus.PASS

    @property
    def proxy_path_works(self) -> bool:
        """The ONLY verdict that may be shown as 'connected via proxy'."""
        return self.status(Stage.PROXY_CONNECTIVITY) is StageStatus.PASS

    def summary(self) -> str:
        parts = [f"{stage.value}={self.status(stage).value}" for stage in Stage]
        verdict = ("proxy path works" if self.proxy_path_works
                   else "proxy path NOT proven")
        return (f"profile={self.profile_name} target={self.target_host} "
                + " ".join(parts) + f" -> {verdict}. {DISCLAIMER}")


# Probe contract: each returns (ok, latency_ms, detail). Real probes would
# be bounded-timeout socket/TLS operations; prototype uses mocks only.
Probe = Callable[[DnsProfile, str], "tuple[bool, Optional[float], str]"]


@dataclass
class MockProbes:
    """Configurable offline probes. Defaults: everything passes."""
    resolution: tuple = (True, 5.0, "mock answer 203.0.113.10")
    tcp: tuple = (True, 20.0, "mock tcp connect")
    tls: tuple = (True, 35.0, "mock tls verified")
    proxy: tuple = (True, 90.0, "mock proxied request")
    calls: list = field(default_factory=list)

    def _make(self, stage: Stage, outcome: tuple) -> Probe:
        def probe(profile: DnsProfile, target: str):
            self.calls.append(stage)
            return outcome
        return probe

    def as_dict(self) -> dict:
        return {Stage.RESOLUTION: self._make(Stage.RESOLUTION, self.resolution),
                Stage.TCP_CONNECTIVITY: self._make(Stage.TCP_CONNECTIVITY, self.tcp),
                Stage.TLS_VERIFICATION: self._make(Stage.TLS_VERIFICATION, self.tls),
                Stage.PROXY_CONNECTIVITY: self._make(Stage.PROXY_CONNECTIVITY, self.proxy)}


def run_dns_checks(profile: DnsProfile, target_host: str,
                   probes: dict) -> DnsTestReport:
    """Run the four stages, keeping their states separate.

    Dependency rule: TLS verification is SKIPPED if TCP failed (nothing to
    verify over). Resolution, TCP, and proxy stages are independent: each
    can pass while another fails, and the report preserves exactly that.
    Missing probes yield NOT_RUN, never an assumed PASS.
    """
    report = DnsTestReport(profile_name=profile.name, target_host=target_host)
    for stage in Stage:
        if stage is Stage.TLS_VERIFICATION and \
                report.status(Stage.TCP_CONNECTIVITY) is StageStatus.FAIL:
            report.results[stage] = StageResult(
                stage, StageStatus.SKIPPED, detail="tcp failed; tls not attempted")
            continue
        probe = probes.get(stage)
        if probe is None:
            report.results[stage] = StageResult(stage, StageStatus.NOT_RUN,
                                                detail="no probe supplied")
            continue
        try:
            ok, latency, detail = probe(profile, target_host)
        except Exception as exc:  # probe error is a FAIL of that stage only
            ok, latency, detail = False, None, f"probe error: {exc}"
        report.results[stage] = StageResult(
            stage, StageStatus.PASS if ok else StageStatus.FAIL,
            latency_ms=latency, detail=detail)
    return report
