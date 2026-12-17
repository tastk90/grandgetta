import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from recipes import (  # noqa: E402
    BUILTIN_RECIPES, Authorization, AuthorizationRequired, PlanStep,
    PrototypeExecutionDisabled, Recipe, RiskLevel, build_plan, get_recipe,
)


def auth(recipe_id, risks=True, irreversible=False):
    return Authorization(recipe_id=recipe_id, acknowledged_risks=risks,
                         acknowledged_irreversible=irreversible)


class RecipeValidationTests(unittest.TestCase):
    def test_builtin_recipes_well_formed(self):
        self.assertEqual(len(BUILTIN_RECIPES), 4)
        for recipe in BUILTIN_RECIPES:
            self.assertTrue(recipe.description)
            for step in recipe.steps:
                if step.mutating and not step.irreversible:
                    self.assertTrue(step.rollback_action,
                                    f"{recipe.recipe_id}/{step.action}")

    def test_mutating_step_without_rollback_rejected(self):
        with self.assertRaises(ValueError):
            PlanStep("do-thing", "target", "desc")

    def test_system_networking_cannot_be_low_risk(self):
        with self.assertRaises(ValueError):
            Recipe("x", "t", "d",
                   (PlanStep("a", "t", "d", mutating=False),),
                   risk=RiskLevel.LOW, touches_system_networking=True)


class AuthorizationGateTests(unittest.TestCase):
    def test_low_risk_app_internal_needs_no_authorization(self):
        plan = build_plan(get_recipe("review-quarantined-proxies"))
        self.assertTrue(plan.dry_run)

    def test_system_recipes_require_explicit_authorization(self):
        for recipe_id in ("dns-profile-switch", "system-proxy-plan",
                          "firewall-allowlist-plan"):
            recipe = get_recipe(recipe_id)
            with self.assertRaises(AuthorizationRequired, msg=recipe_id):
                build_plan(recipe)                       # none
            with self.assertRaises(AuthorizationRequired, msg=recipe_id):
                build_plan(recipe, authorization=True)   # bare bool refused
            with self.assertRaises(AuthorizationRequired, msg=recipe_id):
                build_plan(recipe, auth("some-other-recipe"))
            with self.assertRaises(AuthorizationRequired, msg=recipe_id):
                build_plan(recipe, auth(recipe_id, risks=False))
            plan = build_plan(recipe, auth(recipe_id))
            self.assertTrue(plan.dry_run)

    def test_irreversible_steps_need_extra_acknowledgement(self):
        recipe = Recipe(
            "wipe-example", "t", "d",
            (PlanStep("wipe", "target", "desc", irreversible=True),),
            risk=RiskLevel.HIGH, touches_system_networking=True)
        with self.assertRaises(AuthorizationRequired):
            build_plan(recipe, auth("wipe-example"))
        plan = build_plan(recipe, auth("wipe-example", irreversible=True))
        self.assertIn("NO ROLLBACK", plan.render())
        self.assertIn("[IRREVERSIBLE]", plan.render())


class PlanTests(unittest.TestCase):
    def test_plan_has_forward_and_rollback_in_reverse(self):
        recipe = get_recipe("firewall-allowlist-plan")
        plan = build_plan(recipe, auth(recipe.recipe_id))
        text = plan.render()
        self.assertIn("dry-run, nothing executed", text)
        self.assertIn("add-firewall-allow-rules", text)
        self.assertIn("remove-added-firewall-rules", text)
        self.assertEqual(len(plan.rollback_steps), 1)

    def test_execute_always_disabled_in_prototype(self):
        for recipe in BUILTIN_RECIPES:
            authorization = auth(recipe.recipe_id) \
                if recipe.requires_authorization else None
            plan = build_plan(recipe, authorization)
            with self.assertRaises(PrototypeExecutionDisabled):
                plan.execute()
            with self.assertRaises(PrototypeExecutionDisabled):
                plan.execute(authorization=auth(recipe.recipe_id))

    def test_dns_recipe_never_claims_bypass(self):
        recipe = get_recipe("dns-profile-switch")
        self.assertIn("does not bypass", recipe.description)


if __name__ == "__main__":
    unittest.main()
