# Grandgetta modules — architecture, dependency analysis, threat model

Experimental prototypes only (branch `experiment/modules`). Nothing here is
integrated into the production core, replaces the panel UI, or ships in a
release. The shipped panel UI is the original Sanaei 3x-ui; Kasra's DLN
Liquid Circle design is the target panel UI verbatim once adopted. Themes in
this directory are design-token exploration only.

## Existing architecture (inspected)

- Rust core, zero dependencies (`rust/Cargo.toml` empty `[dependencies]`),
  std-only, panel HTTP server with `/api/health`, `/api/system`,
  `/api/toggles`, `/api/settings`, `/api/configs`, `/api/configs15`,
  `/api/users`, `/api/login`, `/api/logout`, `/api/me`, `/api/carrier`.
- Go fallback core (panel + toggles + settings), known parity gaps (GG-71).
- `ui/` static panel files served by the core; data plane is external
  sing-box/Xray. Management layer stays small for 512 MB / 1-core servers.
- Any module integration must preserve: zero/low dependencies, no
  background workers by default, lazy optional loading, backward
  compatibility, secure-by-default, fail-closed privacy.

## Dependency analysis

| Module | Prototype deps | Integration cost if ever adopted |
|---|---|---|
| A themes | none (vanilla CSS/JS, token JSON) | static files only; shared renderer ~28 KB |
| B theme import | none (vanilla validator) | validator must run server-side too; schema versioning |
| C proxy hub | Python stdlib prototype | real probing needs bounded timeouts, SSRF guards |
| D DNS | Python stdlib prototype | real DoH/DoT needs TLS stack — conflicts with zero-dep Rust core; delegate to system tools or keep external |
| E aggregator | Python stdlib prototype | port parser to Rust std-only; streaming caps already designed |
| F recipes | Python stdlib prototype | executor is the dangerous part; plan-only until separate review |

No large JS framework is justified by any module. Optional modules must
lazy-load and add no polling loops.

## Threat model (per module)

- A: theme tokens are data; renderer uses `textContent` only. Risk: token
  values injected into CSS — mitigated by B's strict validator + contrast
  floors. Themes never see credentials; auth is server-enforced.
- B: imported JSON is untrusted input. Reject code/markup/`url()`/
  handlers/unknown keys/prototype-pollution keys/oversize; 32 KiB cap.
  Residual: validator bugs — keep schema `additionalProperties:false`
  everywhere and adversarial tests mandatory.
- C: public proxy sources are hostile until explicitly trusted
  (quarantine-by-default, no probing while quarantined). Credentials and
  subscription tokens must never reach logs — redaction tested. Real
  health checks add SSRF/port-scan surface; needs allowlist + timeouts.
- D: DNS answers can lie; resolution ≠ TCP ≠ TLS ≠ proxy connectivity —
  four separate states, only the last means the path works. DNS alone
  does not bypass network restrictions; never claim otherwise. DoH/DoT
  endpoints are third parties who see query metadata.
- E: subscription blobs are untrusted, possibly huge/malformed; bounded
  streaming parser with size/count caps, error samples redacted, malformed
  input never crashes. Export must not leak tokens into logs.
- F: recipes that touch networking/firewall are plan-only with mandatory
  rollback plans and an explicit authorization gate; no executor exists
  in the prototype and none may be attached without separate review.

## Recommendation

Keep all six experimental. Best future-integration candidates, in order:
E (aggregator parser, Rust port), B (theme import validator), A (token
themes as optional static skins). C/D need real-network design review;
F stays plan-only. Nothing integrates before v1.0.8 validation completes
and Kasra explicitly approves architecture.
