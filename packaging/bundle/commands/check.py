#!/usr/bin/env python3
"""Fail when a command check differs that is not on the accepted list.

  check.py RESULTS.json ACCEPTED.txt

harness.py records differences and succeeds; this decides. ACCEPTED.txt names one case per line,
with # comments. Standard library only.
"""
import json
import sys
from pathlib import Path


def main():
    results, accepted_file = sys.argv[1:3]
    cases = json.loads(Path(results).read_text(encoding="utf-8"))["cases"]
    accepted = set()
    for line in Path(accepted_file).read_text(encoding="utf-8").splitlines():
        name = line.split("#", 1)[0].strip()
        if name:
            accepted.add(name)
    total = len(list((Path(__file__).parent / "cases").glob("*.sh")))
    if len(cases) != total:
        sys.exit(f"{len(cases)} results for {total} cases")
    failed = {c["case"] for c in cases if c["status"] != "pass"}
    for name in sorted(accepted - failed):
        print(f"now passes, take it off the list: {name}")
    new = sorted(failed - accepted)
    if new:
        sys.exit("differs from Linux and is not accepted: " + ", ".join(new))
    print(f"{total - len(failed)} of {total} as on Linux, {len(failed)} accepted differences")


if __name__ == "__main__":
    main()
