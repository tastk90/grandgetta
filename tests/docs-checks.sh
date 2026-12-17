#!/usr/bin/env bash
# Grandgetta — documentation / branding checks (separated from the
# functional suite on 2026-12-17 so README wording changes cannot fail
# functional CI, and functional changes cannot hide docs regressions).
#
# These are the SAME assertions that used to live inline in
# tests/run-tests.sh and tests/release-assets.sh — moved, labelled,
# not deleted or weakened:
#   - legacy theme branding is absent
#   - stock Sanaei UI documented fa/en + intro site
#   - star request fa/en/ru + AI guide
#   - readme-badge-stable
#
# Run explicitly:   bash tests/docs-checks.sh
# Or via the suite: GG_DOCS_CHECKS=1 bash tests/run-tests.sh
# CI must run this as its own job/step (see validation-prep report for
# the exact workflow change; workflows are not changed by this branch).
set -uo pipefail
cd "$(dirname "$0")/.." || exit 1
FAIL=0
pass() { printf 'PASS  docs-checks: %s\n' "$*"; }
fail() { printf 'FAIL  docs-checks: %s\n' "$*"; FAIL=$((FAIL + 1)); }

echo "== docs/branding checks (not functional tests) =="

! grep -R -qiE 'DLN|Liquid Circle' ui docs/index.html README.md README.en.md README.fa_IR.md README.ru_RU.md llms.txt docs/en/panel.md docs/fa/panel.md \
  && pass "legacy theme branding is absent" || fail "legacy theme branding left behind"
grep -qi 'original Sanaei 3x-ui' README.md && grep -q 'رابط اصلی ثنایی' README.fa_IR.md \
  && grep -qi 'original Sanaei' docs/index.html \
  && pass "stock Sanaei UI documented fa/en + intro site" || fail "stock UI docs"
grep -q "Star" README.md && grep -q "Star" README.fa_IR.md && grep -q "Star" README.en.md && grep -q "Star" README.ru_RU.md && grep -q "AI-GUIDE" README.md \
  && pass "star request fa/en/ru + AI guide + intro site" || fail "star/AI-guide/site"

STABLE="$(cat STABLE_VERSION)"
grep -q "version-v$STABLE-blue" README.md && grep -q "version-v$STABLE-blue" README.fa_IR.md \
  && pass "readme-badge-stable" || fail "readme-badge-stable"

if [ "$FAIL" = 0 ]; then
  echo "ALL DOCS/BRANDING CHECKS PASSED"
else
  echo "$FAIL DOCS/BRANDING CHECK(S) FAILED"
fi
exit "$FAIL"
