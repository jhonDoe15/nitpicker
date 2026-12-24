import ast
import unittest
from unittest.mock import patch

from tests import rules_path  # noqa: F401
from design.decisions import decisions


def fact_of(*arms):
    cases = "\n".join(f"    case {arm}" for arm in arms)
    match = ast.parse(f"match mode:\n{cases}").body[0]
    with patch.object(decisions, "subject_id", return_value="Mode"):
        return decisions.match_decision(None, match)


class SelectsTest(unittest.TestCase):
    def test_a_match_that_answers_yes_or_no_only_asks(self):
        fact = fact_of("'a' | 'b': return True", "_: return False")
        self.assertEqual(
            fact,
            {"subject": "Mode", "groups": [["a", "b"]], "line": 1, "otherwise": True},
        )

    def test_an_arm_that_does_nothing_or_fails_says_nothing(self):
        idle = (
            "pass",
            "...",
            "raise ValueError(mode)",
            "assert_never(mode)",
            "typing.assert_never(mode)",
        )
        for body in idle:
            with self.subTest(body=body):
                self.assertNotIn("selects", fact_of("'a': return True", f"_: {body}"))

    def test_an_arm_that_does_more_selects(self):
        for body in (
            "return 1",
            "return",
            "x = True",
            "run(mode)",
            "'text'",
            "x(1)(2)",
            "pass; return True",
        ):
            with self.subTest(body=body):
                self.assertTrue(fact_of("'a': return True", f"_: {body}")["selects"])

    def test_a_match_without_constants_or_a_known_subject_is_no_decision(self):
        self.assertIsNone(fact_of("[x]: return True"))
        match = ast.parse("match mode:\n    case 'a': pass").body[0]
        with patch.object(decisions, "subject_id", return_value=None):
            self.assertIsNone(decisions.match_decision(None, match))


if __name__ == "__main__":
    unittest.main()
