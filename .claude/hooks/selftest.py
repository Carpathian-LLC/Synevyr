#!/usr/bin/env python3
"""The hooks domain's check command. Runs every hook test and exits 0 only when all pass."""
import pathlib
import sys
import unittest

TESTS = pathlib.Path(__file__).resolve().parent / "tests"


def main():
    sys.path.insert(0, str(TESTS))
    suite = unittest.defaultTestLoader.discover(str(TESTS), top_level_dir=str(TESTS))
    result = unittest.TextTestRunner(verbosity=1).run(suite)
    # A suite that found nothing proved nothing, so it must not pass.
    return 0 if result.wasSuccessful() and result.testsRun else 1


if __name__ == "__main__":
    sys.exit(main())
