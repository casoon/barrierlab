#!/usr/bin/env python3
"""Download the UK GDS Accessibility Tool Audit test cases into a local cache (not committed).

Usage: python3 xtask/gds/fetch.py [cache-dir]   (default: target/gds-audit)

Downloads the upstream repository archive from
https://github.com/alphagov/accessibility-tool-audit (MIT License, Crown Copyright
Government Digital Service) plus commit metadata into <cache>. Third-party test
files are fetched for a run, never vendored into this repository.
"""

import io
import json
import sys
import tarfile
import urllib.request
from pathlib import Path

REPO = "alphagov/accessibility-tool-audit"
COMMIT_URL = f"https://api.github.com/repos/{REPO}/commits/HEAD"
ARCHIVE_URL = f"https://codeload.github.com/{REPO}/tar.gz/HEAD"


def get(url: str) -> bytes:
    req = urllib.request.Request(url, headers={"User-Agent": "barrierlab-gds-runner"})
    with urllib.request.urlopen(req, timeout=60) as r:
        return r.read()


def main() -> None:
    cache = Path(sys.argv[1] if len(sys.argv) > 1 else "target/gds-audit")
    cache.mkdir(parents=True, exist_ok=True)

    commit_raw = get(COMMIT_URL)
    (cache / "commit.json").write_bytes(commit_raw)
    commit = json.loads(commit_raw)
    sha = commit["sha"]
    date = commit["commit"]["committer"]["date"]

    archive_raw = get(ARCHIVE_URL)
    with tarfile.open(fileobj=io.BytesIO(archive_raw), mode="r:gz") as tf:
        for member in tf.getmembers():
            parts = Path(member.name).parts
            if len(parts) <= 1:
                continue
            rel = Path(*parts[1:])
            if rel.is_absolute() or ".." in rel.parts:
                continue
            dest = cache / rel
            if member.isdir():
                dest.mkdir(parents=True, exist_ok=True)
            elif member.isfile():
                dest.parent.mkdir(parents=True, exist_ok=True)
                extracted = tf.extractfile(member)
                if extracted is not None:
                    dest.write_bytes(extracted.read())

    tests = json.loads((cache / "tests.json").read_text(encoding="utf-8"))
    count = sum(len(cases) for cases in tests.values())
    print(f"{count} GDS test cases in {cache} (commit {sha[:12]}, {date})", file=sys.stderr)


if __name__ == "__main__":
    main()
