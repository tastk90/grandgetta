"""Synthetic benchmark for the aggregator streaming parser.

Generates 10k fake vless links, streams them in 64 KiB chunks, and reports
throughput + peak traced memory. Offline; no real subscription sources.
Run: python3 benchmark.py [count]
"""
import sys
import time
import tracemalloc

from aggregator import ParseStats, iter_nodes


def synthetic_links(count: int) -> bytes:
    lines = []
    for i in range(count):
        fake_uuid = f"00000000-0000-4000-8000-{i:012d}"
        lines.append(f"vless://{fake_uuid}@node{i}.example.com:443"
                     f"?security=tls&type=tcp#node-{i}")
    return ("\n".join(lines) + "\n").encode()


def main() -> None:
    count = int(sys.argv[1]) if len(sys.argv) > 1 else 10_000
    data = synthetic_links(count)
    chunks = [data[i:i + 65536] for i in range(0, len(data), 65536)]

    # Pass 1 (timing, no tracemalloc -- it distorts throughput ~9x here):
    # count only, retain nothing but dedup hashes.
    stats = ParseStats()
    start = time.perf_counter()
    seen = sum(1 for _ in iter_nodes(chunks, stats=stats))
    elapsed = time.perf_counter() - start

    # Pass 2 (memory only).
    tracemalloc.start()
    sum(1 for _ in iter_nodes(chunks, stats=ParseStats()))
    _current, peak = tracemalloc.get_traced_memory()
    tracemalloc.stop()

    print(f"links={count} input_bytes={len(data)} parsed={seen} "
          f"errors={stats.errors} duplicates={stats.duplicates}")
    print(f"streaming: {elapsed:.3f}s  {count / elapsed:,.0f} links/s  "
          f"{len(data) / elapsed / 1e6:.2f} MB/s  "
          f"peak_traced={peak / 1024:.0f} KiB")


if __name__ == "__main__":
    main()
