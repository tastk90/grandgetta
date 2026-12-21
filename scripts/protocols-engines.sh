#!/usr/bin/env bash
# Download-on-demand protocol engines, pinned + checksummed.
# Nothing here runs at install time or when a protocol is off:
# fetch only the engine for a protocol you actually enabled.
#
#   scripts/protocols-engines.sh sing-box|xray|mtg|amneziawg [dest-dir]
#
# sing-box 1.14.9: VLESS/VMess/Trojan/SS2022/ShadowTLS/AnyTLS/Naive/
#   Hysteria2/TUIC/WireGuard/TUN/HTTP/Mixed/SOCKS/Tunnel inbounds.
#   (MASQUE server is not in sing-box 1.14; it lands in 1.15.)
# Xray 26.11.9: MASQUE (CONNECT-IP) inbound/outbound. Same version
#   the bundled 3x-ui v3.12.0 ships.
# mtg 2.3.0: MTProto FakeTLS.
# AmneziaWG: no official release binary exists. The kernel module
#   (awg/awg-quick, root) is the production path; this script builds
#   amneziawg-go from the pinned source tag when Go is available.
set -euo pipefail
ENGINE="${1:-}"; DEST="${2:-$HOME/.gak-panel/bin}"
mkdir -p "$DEST"
arch() { case "$(uname -m)" in x86_64) echo amd64;; aarch64|arm64) echo arm64;; *) echo "";; esac; }
A="$(arch)"; [ -n "$A" ] || { echo "unsupported arch $(uname -m)" >&2; exit 1; }
fetch() { # url sha256 outfile
  local tmp; tmp="$(mktemp -d)"
  curl -fsSL -o "$tmp/dl" "$1"
  echo "$2  $tmp/dl" | sha256sum -c - >/dev/null || {
    echo "sha256 mismatch for $1 — refusing unverified engine" >&2; rm -rf "$tmp"; exit 1; }
  mv "$tmp/dl" "$3"; rm -rf "$tmp"
}
case "$ENGINE" in
  sing-box)
    ver=1.14.9
    case "$A" in
      amd64) sha=24cadd90f6907ea0c5786a7dd61a3bfc1aa6b6fd0c4455fcf8737b57f6018f33 ;;
      *) echo "no pinned sha256 for sing-box $ver linux-$A yet; set GAK_SINGBOX_SHA256" >&2
         sha="${GAK_SINGBOX_SHA256:-}"; [ -n "$sha" ] || exit 1 ;;
    esac
    tmp="$(mktemp -d)"
    fetch "https://github.com/SagerNet/sing-box/releases/download/v$ver/sing-box-$ver-linux-$A.tar.gz" "$sha" "$tmp/sb.tgz"
    tar -xzf "$tmp/sb.tgz" -C "$tmp"
    install -m 755 "$tmp/sing-box-$ver-linux-$A/sing-box" "$DEST/sing-box"
    # NaiveProxy outbound (client side) needs libcronet next to the binary.
    [ -f "$tmp/sing-box-$ver-linux-$A/libcronet.so" ] && \
      install -m 755 "$tmp/sing-box-$ver-linux-$A/libcronet.so" "$DEST/libcronet.so" || true
    rm -rf "$tmp"; "$DEST/sing-box" version | head -1 ;;
  xray)
    ver=26.11.9
    case "$A" in
      amd64) asset=Xray-linux-64.zip
             sha=b651f7e1d9966ee2c1b1ee1bf8b52c72771824d3065dce96bbc8bcc19ed95f82 ;;
      *) echo "no pinned sha256 for xray $ver linux-$A yet; set GAK_XRAY_SHA256" >&2
         asset=Xray-linux-arm64-v8a.zip; sha="${GAK_XRAY_SHA256:-}"; [ -n "$sha" ] || exit 1 ;;
    esac
    tmp="$(mktemp -d)"
    fetch "https://github.com/XTLS/Xray-core/releases/download/v$ver/$asset" "$sha" "$tmp/xray.zip"
    (cd "$tmp" && unzip -o -q xray.zip xray geoip.dat geosite.dat)
    install -m 755 "$tmp/xray" "$DEST/xray"
    # geoip:private routing rules need the data files next to the binary.
    install -m 644 "$tmp/geoip.dat" "$DEST/geoip.dat"
    install -m 644 "$tmp/geosite.dat" "$DEST/geosite.dat"
    rm -rf "$tmp"
    "$DEST/xray" version | head -1 ;;
  mtg)
    ver=2.3.0
    case "$A" in
      amd64) sha=11c038ea5eeebd5d49148048975c24f7b0c4fa4c1cf4f15a2410203e2da01812 ;;
      *) echo "no pinned sha256 for mtg $ver linux-$A yet; set GAK_MTG_SHA256" >&2
         sha="${GAK_MTG_SHA256:-}"; [ -n "$sha" ] || exit 1 ;;
    esac
    tmp="$(mktemp -d)"
    fetch "https://github.com/9seconds/mtg/releases/download/v$ver/mtg-$ver-linux-$A.tar.gz" "$sha" "$tmp/mtg.tgz"
    tar -xzf "$tmp/mtg.tgz" -C "$tmp"
    install -m 755 "$tmp/mtg-$ver-linux-$A/mtg" "$DEST/mtg"; rm -rf "$tmp"
    "$DEST/mtg" --version ;;
  amneziawg)
    tag=v3.1.20261116
    if command -v awg >/dev/null 2>&1; then
      echo "awg already installed: $(awg --version 2>/dev/null || echo present)"; exit 0
    fi
    if ! command -v go >/dev/null 2>&1; then
      cat >&2 <<EOF
AmneziaWG has no official release binary. Options:
  1. Kernel module (production, root): install the amneziawg package
     for your distro (awg + awg-quick), then: awg-quick up awg0
  2. Userspace amneziawg-go $tag from source: install Go, re-run this.
Nothing was downloaded or installed.
EOF
      exit 1
    fi
    tmp="$(mktemp -d)"
    git clone -q --depth 1 --branch "$tag" \
      https://github.com/amnezia-vpn/amneziawg-go "$tmp/src"
    (cd "$tmp/src" && go build -o "$DEST/amneziawg-go" .)
    rm -rf "$tmp"; echo "built $DEST/amneziawg-go from amneziawg-go $tag" ;;
  *)
    echo "usage: $0 sing-box|xray|mtg|amneziawg [dest-dir]" >&2; exit 2 ;;
esac
