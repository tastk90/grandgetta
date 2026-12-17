/*
 * MOCK data only — prototype. Shapes mirror the real panel API fields read
 * by ui/panel.js (see ../CONTRACTS.md). No fetch, no polling, no credentials:
 * the renderer consumes these constants exactly as it would consume parsed
 * JSON responses, so swapping in real responses needs no component changes.
 */
"use strict";

window.GGMockApi = (() => {
  // GET /api/health
  const health = { ok: true };
  // GET /api/system
  const system = { rss_mb: 18.42, mem_available_kb: 734003, load1: 0.37, uptime_s: 259200, version: "prototype" };
  // GET /api/toggles — boolean feature flags, names are mock examples.
  const toggles = { auto_switch: true, cdn_front: true, udp_routes: false, gaming_route: true, tls_fallback: true };
  // GET /api/configs15 — [id, name_fa, city, country, protocol, transport, role, security, port]
  const rows = [
    ["ca-1", "کانادا ۱", "Toronto", "Canada", "vless", "ws", "cdn-ready", "tls", 443],
    ["ca-2", "کانادا ۲", "Vancouver", "Canada", "vless", "grpc", "main", "tls", 8443],
    ["us-1", "آمریکا ۱", "Los Angeles", "America", "vless", "ws", "cdn-ready", "tls", 443],
    ["us-2", "آمریکا ۲", "New York", "America", "trojan", "tcp", "main", "tls", 443],
    ["us-3", "آمریکا ۳", "Dallas", "America", "hysteria2", "udp", "fast-udp", "tls", 8443],
    ["de-1", "آلمان ۱", "Frankfurt", "Germany", "vless", "ws", "main", "tls", 443],
    ["de-2", "آلمان ۲", "Berlin", "Germany", "vmess", "ws", "tls-fallback", "tls", 8080],
    ["se-1", "سوئد ۱", "Stockholm", "Sweden", "vless", "grpc", "heavy-filter-backup", "tls", 8443],
    ["jp-1", "ژاپن ۱", "Tokyo", "Japan", "trojan", "tcp", "gaming-low-ping", "tls", 443],
    ["fr-1", "فرانسه ۱", "Paris", "France", "vless", "ws", "main", "tls", 443],
    ["fi-1", "فنلاند ۱", "Helsinki", "Finland", "vless", "grpc", "heavy-filter-backup", "tls", 8443],
    ["it-1", "ایتالیا ۱", "Milan", "Italy", "vmess", "ws", "tls-fallback", "tls", 8080],
    ["gb-1", "انگلیس ۱", "London", "Britain", "vless", "ws", "cdn-ready", "tls", 443],
    ["tr-1", "ترکیه ۱", "Istanbul", "Turkey", "hysteria2", "udp", "gaming-low-ping", "tls", 8443],
    ["de-3", "آلمان ۳", "Munich", "Germany", "trojan", "tcp", "fast-udp", "tls", 443],
  ];
  const configs15 = {
    configs: rows.map(([id, name_fa, city, country, protocol, transport, role, security, port]) =>
      ({ id, name_fa, city, country, protocol, transport, role, security, port })),
    auto_switch: { selector_default: "auto" },
    metadata_only: true,
  };
  // POST /api/login is intentionally NOT mocked with a credential: the
  // prototype login form is disabled and never sends anything (CONTRACTS.md).
  return { health, system, toggles, configs15 };
})();
