# Module F — Connectivity recipes prototype (experiment)

Prototype only. Not wired into the production core.

## What a recipe is

A reusable connectivity profile: `Recipe(recipe_id, title, description,
steps, risk, touches_system_networking)`. Each `PlanStep` has a clear
human description, and every mutating step must declare its
`rollback_action` (or be flagged `irreversible`) — enforced at
construction.

Builtin recipes: `review-quarantined-proxies` (LOW, app-internal),
`dns-profile-switch` (MEDIUM; description states DNS alone does not
bypass restrictions), `system-proxy-plan` (MEDIUM),
`firewall-allowlist-plan` (HIGH).

## Dry-run / plan-only, with an explicit authorization gate

- `build_plan(recipe, authorization)` produces a forward plan **and** a
  rollback plan (reverse order) and executes nothing.
- Recipes touching system networking/firewall (or above LOW risk) require
  an `Authorization` naming the **exact** recipe id with
  `acknowledged_risks=True`; irreversible steps additionally require
  `acknowledged_irreversible=True`. A bare boolean is refused.
- `Plan.execute()` raises `PrototypeExecutionDisabled` unconditionally —
  even with authorization. System networking/firewall changes are
  plan-only in this prototype; a production executor would be a separate,
  reviewed component consuming this plan contract.

## Run tests

```sh
python3 -m unittest discover -s experiments/modules/recipes -v
```
