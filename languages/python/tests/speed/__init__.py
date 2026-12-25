"""Puts the rule and fact tree modules on the import path, as the scripts do."""

import sys
from pathlib import Path

sys.dont_write_bytecode = True
PYTHON_ROOT = Path(__file__).resolve().parents[2]
for folder in ("rules", "adapters/facts/trees"):
    sys.path.insert(0, str(PYTHON_ROOT / folder))
