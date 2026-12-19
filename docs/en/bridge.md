# GrandBridge — standard upstream exits

GrandBridge turns every connection source into one standard "exit" so a server admin can pick a different upstream route per user or group; the end user keeps a normal subscription.

Sources: Firefox VPN, WebRTC (experimental adapter), Tor, WARP, SSH, VPNGate, HTTP proxy, and SOCKS5.

## Capability truth

- **Firefox VPN**: SOCKS5 CONNECT only, TCP only, web ports 80/443/8080/8443 only, no UDP. Real Firefox routing is NOT VERIFIED yet; treat it as personal use only — no redistribution, resale, or public-sale claim (Mozilla's terms and the limited account quota are not cleared for that).
- **Tor and SSH**: TCP only, no UDP.
- **WARP, VPNGate, SOCKS5**: TCP and UDP (configuration dependent).
- **WebRTC/uProxy**: an old project; present-day readiness is unverified, experimental adapter only.

## Safe behavior

- **OFF by default**; a disabled module costs zero extra RAM/CPU.
- UDP never lands on a TCP-only exit (Firefox/Tor/SSH); non-web ports never land on Firefox.
- DNS is resolved only at the upstream; an exit without remote DNS is never selected.
- **Fail-closed (route resolver design)**: with no healthy exit the resolved route is blocked and never resolves to Direct, unless the admin explicitly allowed it. This is resolver/config-level behaviour, not a proven traffic kill switch (`kill_switch=false`) until real config traffic is tunnel-tested.
- Exhausted quota is skipped automatically; 3 consecutive failures mark an exit unhealthy, with automatic recovery after a successful probe.
- The pick is stable per user (steady IP while the exit is healthy) and groups are isolated.
- Exit health is probed with a real TCP connect to the local adapter.

## Ultra-optimized

One exit is exactly 32 bytes; the whole 64-exit table with precomputed masks is ~2.6 KB. Selection is bitmask AND + popcount with zero heap allocation (core benchmark: ~21.5 ns per resolve).

## Honest: not proven yet

Routing real user config traffic through these exits is not wired or tunnel-tested yet (`not_routed_to_configs_yet`, `kill_switch=false`); GrandBridge is currently the exit manager, health prober, and route resolver. A live Firefox account/quota connection is NOT VERIFIED (personal use only, no redistribution) and live WebRTC/WARP adapters are also not tested yet.

If Grandgetta helps you, star it on GitHub ⭐
