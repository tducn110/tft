#!/usr/bin/env python3
"""Compare explicitly labeled fields against replay_frame JSON.

Usage: python3 scripts/compare-replay.py actual.json labels.json
Omitted keys are unscored. null is an explicit label, not an omitted one.
Arrays are positional; use them for shop, augment, or slot-index checks.
"""
import json
import sys
from pathlib import Path

MISSING = object()


def compare(expected, actual, path="$"):
    if isinstance(expected, dict):
        if not isinstance(actual, dict):
            yield path, expected, actual
            return
        for key, value in expected.items():
            yield from compare(value, actual.get(key, MISSING), f"{path}.{key}")
    elif isinstance(expected, list):
        if not isinstance(actual, list):
            yield path, expected, actual
            return
        if len(expected) != len(actual):
            yield f"{path}.length", len(expected), len(actual)
        for index, value in enumerate(expected):
            item = actual[index] if index < len(actual) else MISSING
            yield from compare(value, item, f"{path}[{index}]")
    else:
        yield path, expected, actual


def main():
    if len(sys.argv) != 3:
        raise SystemExit(__doc__)
    actual, labels = [json.loads(Path(p).read_text(encoding="utf-8")) for p in sys.argv[1:]]
    if not isinstance(actual, dict) or not isinstance(labels, dict):
        raise SystemExit("Actual and labels must be JSON objects.")
    rows = list(compare(labels, actual))
    if not rows:
        raise SystemExit("No labeled fields to compare.")
    mismatches = [
        {"field": field, "expected": exp, "actual": None if got is MISSING else got,
         "missing": got is MISSING}
        for field, exp, got in rows if type(exp) is not type(got) or exp != got
    ]
    print(json.dumps({
        "checked": len(rows), "passed": len(rows) - len(mismatches),
        "mismatches": mismatches,
    }, ensure_ascii=False, indent=2))
    return int(bool(mismatches))


if __name__ == "__main__":
    sys.exit(main())
