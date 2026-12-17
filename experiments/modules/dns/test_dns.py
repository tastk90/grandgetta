import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from dns_prototype import (  # noqa: E402
    DISCLAIMER, EXAMPLE_PROFILES, DnsMode, DnsProfile, MockProbes, Stage,
    StageStatus, run_dns_checks,
)

DOH = [p for p in EXAMPLE_PROFILES if p.mode is DnsMode.DOH][0]


class ProfileTests(unittest.TestCase):
    def test_example_profiles_valid_and_carry_disclaimer(self):
        self.assertEqual(len(EXAMPLE_PROFILES), 4)
        for profile in EXAMPLE_PROFILES:
            self.assertIn("does not bypass", profile.to_dict()["disclaimer"])

    def test_invalid_profiles_rejected(self):
        with self.assertRaises(ValueError):  # plain without servers
            DnsProfile("x", DnsMode.PLAIN, "d")
        with self.assertRaises(ValueError):  # non-IP server
            DnsProfile("x", DnsMode.PLAIN, "d", servers=("not-an-ip",))
        with self.assertRaises(ValueError):  # DoH must be https
            DnsProfile("x", DnsMode.DOH, "d",
                       doh_url="http://dns.example.com/dns-query")
        with self.assertRaises(ValueError):  # DoT needs auth hostname
            DnsProfile("x", DnsMode.DOT, "d")


class StagedCheckTests(unittest.TestCase):
    def run_checks(self, probes):
        return run_dns_checks(DOH, "target.example.com", probes.as_dict())

    def test_all_pass_proxy_path_works(self):
        report = self.run_checks(MockProbes())
        for stage in Stage:
            self.assertIs(report.status(stage), StageStatus.PASS)
        self.assertTrue(report.proxy_path_works)

    def test_resolution_pass_alone_proves_nothing(self):
        # Classic trap: DNS answers, but everything else is blocked.
        probes = MockProbes(tcp=(False, None, "tcp timeout"),
                            proxy=(False, None, "proxy unreachable"))
        report = self.run_checks(probes)
        self.assertTrue(report.resolution_ok)
        self.assertIs(report.status(Stage.TCP_CONNECTIVITY), StageStatus.FAIL)
        self.assertIs(report.status(Stage.TLS_VERIFICATION),
                      StageStatus.SKIPPED)  # depends on TCP
        self.assertIs(report.status(Stage.PROXY_CONNECTIVITY),
                      StageStatus.FAIL)
        self.assertFalse(report.proxy_path_works)
        self.assertIn("NOT proven", report.summary())
        self.assertIn(DISCLAIMER, report.summary())

    def test_tls_failure_distinct_from_tcp_and_proxy(self):
        probes = MockProbes(tls=(False, None, "cert verify failed"))
        report = self.run_checks(probes)
        self.assertIs(report.status(Stage.TCP_CONNECTIVITY), StageStatus.PASS)
        self.assertIs(report.status(Stage.TLS_VERIFICATION), StageStatus.FAIL)
        # Proxy stage is independent and still reported on its own merits.
        self.assertIs(report.status(Stage.PROXY_CONNECTIVITY),
                      StageStatus.PASS)

    def test_resolution_failure_does_not_mask_other_stages(self):
        probes = MockProbes(resolution=(False, None, "NXDOMAIN (mock)"))
        report = self.run_checks(probes)
        self.assertFalse(report.resolution_ok)
        self.assertIs(report.status(Stage.TCP_CONNECTIVITY), StageStatus.PASS)
        self.assertTrue(report.proxy_path_works)

    def test_missing_probe_is_not_run_never_pass(self):
        report = run_dns_checks(DOH, "t.example.com", {})
        for stage in Stage:
            self.assertIs(report.status(stage), StageStatus.NOT_RUN)
        self.assertFalse(report.proxy_path_works)

    def test_probe_exception_fails_only_that_stage(self):
        probes = MockProbes().as_dict()

        def boom(_profile, _target):
            raise RuntimeError("mock explosion")
        probes[Stage.RESOLUTION] = boom
        report = run_dns_checks(DOH, "t.example.com", probes)
        self.assertIs(report.status(Stage.RESOLUTION), StageStatus.FAIL)
        self.assertIs(report.status(Stage.PROXY_CONNECTIVITY),
                      StageStatus.PASS)


if __name__ == "__main__":
    unittest.main()
