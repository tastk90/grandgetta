"""Module F prototype: connectivity recipes (experiment only).

Reusable connectivity profiles ("recipes") with clear descriptions and
reversible changes. In this prototype EVERYTHING is dry-run / plan-only:

- Building a plan requires passing an explicit authorization gate
  (``Authorization`` naming the exact recipe id + risk acknowledgement)
  for any recipe that touches system networking/firewall state.
- ``Plan.execute()`` executes NOTHING, ever, in this prototype: it raises
  ``PrototypeExecutionDisabled`` even with authorization. A production
  implementation would need a separate, reviewed executor; the plan +
  rollback plan produced here are the contract it would consume.
- Every mutating step must declare its rollback; recipes are validated at
  construction. Irreversible steps are flagged and need extra
  acknowledgement in the authorization.
"""
from __future__ import annotations

from dataclasses import dataclass, field
from enum import Enum


class RiskLevel(Enum):
    LOW = "low"          # app-internal setting only
    MEDIUM = "medium"    # system proxy / DNS setting
    HIGH = "high"        # firewall / routing changes


class AuthorizationRequired(PermissionError):
    pass


class PrototypeExecutionDisabled(RuntimeError):
    pass


@dataclass(frozen=True)
class PlanStep:
    action: str            # machine-ish verb, e.g. "set-system-dns"
    target: str            # what it applies to, e.g. "interface:default"
    description: str       # human explanation shown before any change
    mutating: bool = True
    rollback_action: str = ""   # required iff mutating and reversible
    irreversible: bool = False

    def __post_init__(self) -> None:
        if not self.action or not self.description:
            raise ValueError("step needs action and description")
        if self.mutating and not self.irreversible and not self.rollback_action:
            raise ValueError(
                f"mutating step {self.action!r} must declare a rollback "
                "or be flagged irreversible")


@dataclass(frozen=True)
class Recipe:
    recipe_id: str
    title: str
    description: str
    steps: tuple
    risk: RiskLevel = RiskLevel.LOW
    touches_system_networking: bool = False

    def __post_init__(self) -> None:
        if not self.recipe_id or not self.title or not self.description:
            raise ValueError("recipe needs id, title, description")
        if not self.steps:
            raise ValueError("recipe needs at least one step")
        if self.touches_system_networking and self.risk is RiskLevel.LOW:
            raise ValueError("system-networking recipes cannot be LOW risk")

    @property
    def requires_authorization(self) -> bool:
        return self.touches_system_networking or self.risk is not RiskLevel.LOW

    @property
    def has_irreversible_steps(self) -> bool:
        return any(s.irreversible for s in self.steps)


@dataclass(frozen=True)
class Authorization:
    """Explicit gate: the user names the exact recipe and acknowledges risk.

    A bare boolean is deliberately not accepted anywhere in this module."""
    recipe_id: str
    acknowledged_risks: bool = False
    acknowledged_irreversible: bool = False


@dataclass
class Plan:
    recipe: Recipe
    steps: list = field(default_factory=list)          # forward steps
    rollback_steps: list = field(default_factory=list)  # reverse order
    dry_run: bool = True

    def render(self) -> str:
        lines = [f"PLAN (dry-run, nothing executed): {self.recipe.title}",
                 f"  {self.recipe.description}",
                 f"  risk={self.recipe.risk.value} "
                 f"system_networking={self.recipe.touches_system_networking}"]
        for i, step in enumerate(self.steps, 1):
            flag = " [IRREVERSIBLE]" if step.irreversible else ""
            lines.append(f"  {i}. {step.action} -> {step.target}: "
                         f"{step.description}{flag}")
        lines.append("ROLLBACK PLAN:")
        for i, step in enumerate(self.rollback_steps, 1):
            lines.append(f"  {i}. {step}")
        return "\n".join(lines)

    def execute(self, authorization=None):
        """Prototype: execution is disabled unconditionally."""
        raise PrototypeExecutionDisabled(
            "recipes prototype is plan-only; no system changes are executed")


def build_plan(recipe: Recipe, authorization=None) -> Plan:
    """Produce forward + rollback plan. Executes nothing.

    Authorization gate: recipes touching system networking/firewall (or
    above LOW risk) require an Authorization naming this exact recipe id
    with risks acknowledged; irreversible steps need their own ack."""
    if recipe.requires_authorization:
        if not isinstance(authorization, Authorization):
            raise AuthorizationRequired(
                f"recipe {recipe.recipe_id!r} requires explicit Authorization")
        if authorization.recipe_id != recipe.recipe_id:
            raise AuthorizationRequired(
                "authorization names a different recipe")
        if not authorization.acknowledged_risks:
            raise AuthorizationRequired("risks not acknowledged")
        if recipe.has_irreversible_steps and \
                not authorization.acknowledged_irreversible:
            raise AuthorizationRequired(
                "irreversible steps not acknowledged")
    rollback = []
    for step in reversed(recipe.steps):
        if step.mutating and step.rollback_action:
            rollback.append(f"{step.rollback_action} -> {step.target} "
                            f"(undoes {step.action})")
        elif step.irreversible:
            rollback.append(f"NO ROLLBACK for {step.action} -> {step.target} "
                            "[irreversible]")
    return Plan(recipe=recipe, steps=list(recipe.steps),
                rollback_steps=rollback, dry_run=True)


# ------------------------------------------------------------ builtin recipes
# Descriptions are user-facing; actions are plan vocabulary only.

BUILTIN_RECIPES = (
    Recipe(
        recipe_id="review-quarantined-proxies",
        title="Review quarantined proxies",
        description=("List imported/public proxies held in quarantine and "
                     "let the user explicitly trust or discard each one. "
                     "App-internal only; no system changes."),
        steps=(
            PlanStep("list-quarantined", "proxy-hub",
                     "Show quarantined endpoints with source and expiry",
                     mutating=False),
            PlanStep("record-trust-decisions", "proxy-hub",
                     "Store the user's explicit trust/discard choices",
                     rollback_action="restore-previous-trust-decisions"),
        ),
        risk=RiskLevel.LOW),
    Recipe(
        recipe_id="dns-profile-switch",
        title="Switch DNS profile (plan only)",
        description=("Plan switching the system resolver to a chosen DNS "
                     "profile (plain/DoH/DoT). Note: DNS alone does not "
                     "bypass network restrictions; this only changes name "
                     "resolution. Plan-only in this prototype."),
        steps=(
            PlanStep("snapshot-current-dns", "system-resolver",
                     "Record current resolver settings for rollback",
                     mutating=False),
            PlanStep("set-system-dns", "system-resolver",
                     "Point the system resolver at the chosen profile",
                     rollback_action="restore-snapshot-dns"),
            PlanStep("verify-resolution", "system-resolver",
                     "Run staged checks (resolution/TCP/TLS/proxy kept "
                     "separate); report each state, claim nothing more",
                     mutating=False),
        ),
        risk=RiskLevel.MEDIUM, touches_system_networking=True),
    Recipe(
        recipe_id="system-proxy-plan",
        title="System proxy on/off (plan only)",
        description=("Plan enabling the OS-wide HTTP/SOCKS proxy pointing "
                     "at a trusted local endpoint, with one-step rollback "
                     "to the previous setting. Plan-only here."),
        steps=(
            PlanStep("snapshot-system-proxy", "os-proxy-settings",
                     "Record current OS proxy configuration",
                     mutating=False),
            PlanStep("set-system-proxy", "os-proxy-settings",
                     "Set OS proxy to the trusted local endpoint",
                     rollback_action="restore-snapshot-system-proxy"),
        ),
        risk=RiskLevel.MEDIUM, touches_system_networking=True),
    Recipe(
        recipe_id="firewall-allowlist-plan",
        title="Firewall allowlist (plan only)",
        description=("Plan adding narrowly-scoped firewall allow rules for "
                     "chosen proxy endpoints. Highest care: wrong rules "
                     "can break connectivity. Plan-only here; a real "
                     "executor would need separate review."),
        steps=(
            PlanStep("snapshot-firewall-rules", "host-firewall",
                     "Export current rules for rollback", mutating=False),
            PlanStep("add-firewall-allow-rules", "host-firewall",
                     "Add allow rules scoped to the chosen endpoints/ports",
                     rollback_action="remove-added-firewall-rules"),
            PlanStep("verify-connectivity", "host-firewall",
                     "Re-run staged connectivity checks after the change",
                     mutating=False),
        ),
        risk=RiskLevel.HIGH, touches_system_networking=True),
)


def get_recipe(recipe_id: str) -> Recipe:
    for recipe in BUILTIN_RECIPES:
        if recipe.recipe_id == recipe_id:
            return recipe
    raise KeyError(f"unknown recipe {recipe_id!r}")
