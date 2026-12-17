import os
import sys
import unittest
from datetime import datetime, timedelta, timezone

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from proxy_hub import (  # noqa: E402
    HealthStatus, MockChecker, ProxyHub, TrustState, parse_mtproto_link,
    parse_subscription_source, parse_user_endpoint, redact_text,
)

# Clearly fake placeholder credentials, assembled so no literal token-like
# string sits in the tree (gitleaks hygiene).
FAKE_SECRET = "ab" * 16                     # fake MTProto secret (hex-shaped)
FAKE_PASS = "-".join(["fake", "placeholder", "pass"])
FAKE_TOKEN = "-".join(["fake", "placeholder", "token", "0000"])
NOW = datetime(2026, 12, 17, tzinfo=timezone.utc)


def mtproto_link(secret=FAKE_SECRET, host="proxy.example.com", port=443):
    return f"tg://proxy?server={host}&port={port}&secret={secret}"


class ParseTests(unittest.TestCase):
    def test_mtproto_tg_and_tme_forms(self):
        ep = parse_mtproto_link(mtproto_link())
        self.assertEqual((ep.host, ep.port), ("proxy.example.com", 443))
        ep2 = parse_mtproto_link(
            f"https://t.me/proxy?server=p.example.com&port=8443&secret={FAKE_SECRET}")
        self.assertEqual(ep2.port, 8443)

    def test_mtproto_rejects_garbage(self):
        for bad in ["", "tg://proxy?server=x", "https://evil.example.com/proxy"
                    f"?server=a&port=1&secret={FAKE_SECRET}",
                    mtproto_link(port=99999), mtproto_link(host="bad host!")]:
            with self.assertRaises(ValueError, msg=bad):
                parse_mtproto_link(bad)

    def test_user_endpoint(self):
        ep = parse_user_endpoint(
            f"socks5://alice:{FAKE_PASS}@127.0.0.1:1080#home")
        self.assertEqual((ep.username, ep.label), ("alice", "home"))
        with self.assertRaises(ValueError):
            parse_user_endpoint("ftp://127.0.0.1:21")
        with self.assertRaises(ValueError):
            parse_user_endpoint("socks5://127.0.0.1")  # port required

    def test_subscription_source_https_only(self):
        src = parse_subscription_source(
            "demo", f"https://subs.example.com/{FAKE_TOKEN}/sub")
        self.assertEqual(src.host, "subs.example.com")
        with self.assertRaises(ValueError):
            parse_subscription_source("demo", "http://subs.example.com/sub")


class TrustTests(unittest.TestCase):
    def test_everything_starts_quarantined(self):
        self.assertIs(parse_mtproto_link(mtproto_link()).trust,
                      TrustState.QUARANTINED)
        self.assertIs(parse_user_endpoint("socks5://127.0.0.1:1080").trust,
                      TrustState.QUARANTINED)
        src = parse_subscription_source("d", "https://s.example.com/x")
        self.assertIs(src.trust, TrustState.QUARANTINED)

    def test_trust_requires_explicit_confirm(self):
        ep = parse_mtproto_link(mtproto_link())
        with self.assertRaises(PermissionError):
            ep.trust_explicitly(confirm=False)
        ep.trust_explicitly(confirm=True)
        self.assertIs(ep.trust, TrustState.TRUSTED)


class HubTests(unittest.TestCase):
    def test_duplicate_detection(self):
        hub = ProxyHub()
        _, dup1 = hub.add(parse_mtproto_link(mtproto_link()))
        stored, dup2 = hub.add(parse_mtproto_link(mtproto_link()))
        self.assertFalse(dup1)
        self.assertTrue(dup2)
        self.assertEqual(len(hub), 1)
        self.assertEqual(stored.duplicate_count, 1)
        # Different secret = different endpoint, not a duplicate.
        _, dup3 = hub.add(parse_mtproto_link(mtproto_link(secret="cd" * 16)))
        self.assertFalse(dup3)
        self.assertEqual(len(hub), 2)

    def test_capacity_bound(self):
        hub = ProxyHub(max_endpoints=1)
        hub.add(parse_mtproto_link(mtproto_link()))
        with self.assertRaises(OverflowError):
            hub.add(parse_mtproto_link(mtproto_link(host="other.example.com")))

    def test_expiration_tracking_and_prune(self):
        hub = ProxyHub()
        hub.add(parse_mtproto_link(mtproto_link(),
                                   expires_at=NOW - timedelta(hours=1)))
        hub.add(parse_mtproto_link(mtproto_link(host="b.example.com"),
                                   expires_at=NOW + timedelta(hours=2)))
        hub.add(parse_mtproto_link(mtproto_link(host="c.example.com")))
        self.assertEqual(len(hub.expired(NOW)), 1)
        self.assertEqual(len(hub.expiring_within(timedelta(hours=3), NOW)), 1)
        self.assertEqual(hub.prune_expired(NOW), 1)
        self.assertEqual(len(hub), 2)

    def test_health_gate_quarantine_then_mock_probe(self):
        hub = ProxyHub()
        ep, _ = hub.add(parse_mtproto_link(mtproto_link()))
        checker = MockChecker({"proxy.example.com": (True, 87.5)})
        result = hub.check_health(ep, checker, now=NOW)
        self.assertIs(result.status, HealthStatus.QUARANTINED)
        self.assertEqual(checker.calls, [])  # never probed while quarantined
        ep.trust_explicitly(confirm=True)
        result = hub.check_health(ep, checker, now=NOW)
        self.assertIs(result.status, HealthStatus.HEALTHY)
        self.assertEqual(result.latency_ms, 87.5)

    def test_health_unhealthy_expired_unknown(self):
        hub = ProxyHub()
        ep, _ = hub.add(parse_mtproto_link(
            mtproto_link(), expires_at=NOW + timedelta(days=1)))
        ep.trust_explicitly(confirm=True)
        down = MockChecker(default=(False, None))
        self.assertIs(hub.check_health(ep, down, now=NOW).status,
                      HealthStatus.UNHEALTHY)
        later = NOW + timedelta(days=2)
        self.assertIs(hub.check_health(ep, down, now=later).status,
                      HealthStatus.EXPIRED)

        def boom(_ep):
            raise RuntimeError(f"dial failed secret={FAKE_SECRET}")
        result = hub.check_health(ep, boom, now=NOW)
        self.assertIs(result.status, HealthStatus.UNKNOWN)
        self.assertNotIn(FAKE_SECRET, result.detail)  # error text redacted


class RedactionTests(unittest.TestCase):
    def test_secret_absent_from_all_outputs(self):
        ep = parse_mtproto_link(mtproto_link())
        outputs = [repr(ep), str(ep.to_public_dict()), ep.log_line(),
                   ep.fingerprint]
        for out in outputs:
            self.assertNotIn(FAKE_SECRET, out)
        self.assertEqual(ep.to_public_dict()["credential"], "<redacted>")

    def test_password_and_token_redacted(self):
        ep = parse_user_endpoint(f"socks5://alice:{FAKE_PASS}@127.0.0.1:1080")
        self.assertNotIn(FAKE_PASS, repr(ep) + str(ep.to_public_dict())
                         + ep.log_line())
        src = parse_subscription_source(
            "demo", f"https://subs.example.com/{FAKE_TOKEN}/sub")
        self.assertNotIn(FAKE_TOKEN, repr(src) + str(src.to_public_dict()))

    def test_redact_text_patterns(self):
        line = (f"GET tg://proxy?server=x&secret={FAKE_SECRET} "
                f"socks5://alice:{FAKE_PASS}@h:1080 token={FAKE_TOKEN}")
        out = redact_text(line, secrets=[FAKE_SECRET])
        for secret in (FAKE_SECRET, FAKE_PASS, FAKE_TOKEN):
            self.assertNotIn(secret, out)
        self.assertIn("<redacted>", out)


if __name__ == "__main__":
    unittest.main()
