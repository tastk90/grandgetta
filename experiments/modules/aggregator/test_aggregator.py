import base64
import json
import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from aggregator import (  # noqa: E402
    Limits, ParseStats, export_links, export_subscription_b64, iter_nodes,
    node_to_link, parse_link, parse_subscription,
)

FAKE_UUID = "00000000-0000-4000-8000-000000000001"
FAKE_PASS = "-".join(["fake", "placeholder", "pass"])


def vless(host="node.example.com", port=443, name="demo", params="security=tls"):
    return f"vless://{FAKE_UUID}@{host}:{port}?{params}#{name}"


def vmess(host="vm.example.com", port=8443):
    obj = {"v": "2", "ps": "vm-demo", "add": host, "port": str(port),
           "id": FAKE_UUID, "net": "ws", "tls": "tls", "path": "/ws"}
    return "vmess://" + base64.b64encode(json.dumps(obj).encode()).decode()


def ss_sip002(host="ss.example.com", port=8388):
    userinfo = base64.urlsafe_b64encode(
        f"aes-256-gcm:{FAKE_PASS}".encode()).decode().rstrip("=")
    return f"ss://{userinfo}@{host}:{port}#ss-demo"


def ss_legacy(host="old.example.com", port=8388):
    blob = base64.b64encode(
        f"chacha20-ietf-poly1305:{FAKE_PASS}@{host}:{port}".encode()).decode()
    return f"ss://{blob}#legacy"


def trojan(host="tr.example.com", port=443):
    return f"trojan://{FAKE_PASS}@{host}:{port}?sni={host}#tr-demo"


ALL_LINKS = [vless(), vmess(), ss_sip002(), ss_legacy(), trojan()]


class ParseTests(unittest.TestCase):
    def test_all_formats_parse(self):
        nodes = [parse_link(link) for link in ALL_LINKS]
        self.assertEqual([n.protocol for n in nodes],
                         ["vless", "vmess", "ss", "ss", "trojan"])
        self.assertEqual(nodes[2].method, "aes-256-gcm")
        self.assertEqual(nodes[1].extra["net"], "ws")

    def test_roundtrip_export_reparse_same_fingerprint(self):
        for link in ALL_LINKS:
            node = parse_link(link)
            again = parse_link(node_to_link(node))
            self.assertEqual(node.fingerprint, again.fingerprint, link)

    def test_public_dict_redacts_credential(self):
        for link in ALL_LINKS:
            public = str(parse_link(link).to_public_dict())
            self.assertNotIn(FAKE_PASS, public)
            self.assertNotIn(FAKE_UUID, public)

    def test_invalid_links_raise_valueerror(self):
        bad = ["", "http://example.com", "vless://not-a-uuid@h.example.com:443",
               vless(port=99999), "trojan://@h.example.com:443",
               "vmess://!!!not-base64!!!",
               "vmess://" + base64.b64encode(b"[1,2]").decode(),
               "ss://@@@", "vless://" + FAKE_UUID + "@bad host:443"]
        for link in bad:
            with self.assertRaises(ValueError, msg=link):
                parse_link(link)


class SubscriptionTests(unittest.TestCase):
    def test_plain_and_base64_subscriptions(self):
        plain = ("\n".join(ALL_LINKS) + "\n").encode()
        nodes, stats = parse_subscription(plain)
        self.assertEqual((len(nodes), stats.errors), (5, 0))
        blob = base64.b64encode(plain)
        # Wrapped base64, fed in awkward 7-byte chunks (streaming proof).
        wrapped = b"\n".join(blob[i:i + 40] for i in range(0, len(blob), 40))
        stats2 = ParseStats()
        chunks = [wrapped[i:i + 7] for i in range(0, len(wrapped), 7)]
        nodes2 = list(iter_nodes(chunks, stats=stats2))
        self.assertEqual(len(nodes2), 5)
        self.assertEqual(stats2.errors, 0)

    def test_export_subscription_roundtrip(self):
        nodes, _ = parse_subscription(("\n".join(ALL_LINKS)).encode())
        blob = export_subscription_b64(nodes)
        nodes2, stats = parse_subscription(blob.encode())
        self.assertEqual(len(nodes2), 5)
        self.assertEqual({n.fingerprint for n in nodes},
                         {n.fingerprint for n in nodes2})
        self.assertEqual(len(export_links(nodes).splitlines()), 5)

    def test_dedup(self):
        data = ("\n".join([vless(), vless(), vless(name="renamed"),
                           trojan()])).encode()
        nodes, stats = parse_subscription(data)
        # Renamed copy has same fingerprint (name is not identity).
        self.assertEqual(len(nodes), 2)
        self.assertEqual(stats.duplicates, 2)


class NegativeFuzzTests(unittest.TestCase):
    """Malformed inputs must be counted/skipped, never crash."""

    def test_truncated_base64(self):
        blob = base64.b64encode(("\n".join(ALL_LINKS)).encode())
        for cut in (len(blob) // 2, len(blob) - 3, 5):
            nodes, stats = parse_subscription(blob[:cut])  # no crash
            self.assertIsInstance(nodes, list)
            self.assertGreaterEqual(stats.errors, 0)

    def test_huge_line_discarded_rest_survives(self):
        data = (b"x" * 200_000 + b"\n" + vless().encode() + b"\n")
        nodes, stats = parse_subscription(data)
        self.assertEqual(len(nodes), 1)
        self.assertEqual(stats.oversized_lines, 1)

    def test_null_bytes_and_invalid_utf8(self):
        data = (b"vless://\x00garbage\n\xff\xfe\xfd binary \x80\x81\n"
                + trojan().encode() + b"\n")
        nodes, stats = parse_subscription(data)
        self.assertEqual(len(nodes), 1)
        self.assertGreaterEqual(stats.errors, 2)
        for sample in stats.error_samples:
            self.assertNotIn(FAKE_PASS, sample)

    def test_duplicate_flood_bounded(self):
        data = ((vless() + "\n") * 5000).encode()
        nodes, stats = parse_subscription(data)
        self.assertEqual(len(nodes), 1)
        self.assertEqual(stats.duplicates, 4999)

    def test_garbage_and_empty_inputs(self):
        for data in (b"", b"\n\n\n", b"not a subscription at all!!!",
                     b"://://://", bytes(range(256)) * 4):
            nodes, stats = parse_subscription(data)  # no crash
            self.assertIsInstance(nodes, list)

    def test_caps_enforced(self):
        many = ("\n".join(vless(host=f"n{i}.example.com")
                          for i in range(100))).encode()
        nodes, stats = parse_subscription(many, Limits(max_nodes=10))
        self.assertEqual(len(nodes), 10)
        self.assertTrue(stats.truncated)
        nodes, stats = parse_subscription(many, Limits(max_total_bytes=200))
        self.assertTrue(stats.truncated)
        self.assertLess(len(nodes), 100)

    def test_error_samples_bounded_and_redacted(self):
        bad = "\n".join(f"trojan://{FAKE_PASS}@bad host:{i}" for i in range(50))
        _nodes, stats = parse_subscription(bad.encode())
        self.assertLessEqual(len(stats.error_samples), 20)
        for sample in stats.error_samples:
            self.assertNotIn(FAKE_PASS, sample)


if __name__ == "__main__":
    unittest.main()
