import unittest

from tests import rules_path  # noqa: F401
from time_units.units import converted, unit_of_call_name, unit_of_name


class TimeUnitsTest(unittest.TestCase):
    def test_a_name_that_ends_in_a_unit_has_that_unit(self):
        self.assertEqual(unit_of_name("timeoutMs"), "ms")
        self.assertEqual(unit_of_name("timeout_seconds"), "s")

    def test_a_ratio_or_a_flag_has_no_unit(self):
        self.assertIsNone(unit_of_name("requestsPerSecond"))
        self.assertIsNone(unit_of_name("showSeconds"))

    def test_a_converter_call_does_not_return_its_unit(self):
        self.assertIsNone(unit_of_call_name("ofSeconds"))
        self.assertEqual(unit_of_call_name("elapsedMillis"), "ms")

    def test_multiplying_by_a_thousand_turns_seconds_into_milliseconds(self):
        self.assertEqual(converted("s", 1000, True), "ms")
        self.assertIsNone(converted("s", 7, True))


if __name__ == "__main__":
    unittest.main()
