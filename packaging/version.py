"""Keep the application and package versions in sync with Cargo."""
import re
import subprocess
import sys
import tomllib
from pathlib import Path

def git(*args):
    return subprocess.check_output(["git", *args], text=True).strip()

def version(manifest):
    raw = tomllib.loads(manifest)["package"]["version"]
    if not re.fullmatch(r"(?:0|[1-9]\d*)(?:\.(?:0|[1-9]\d*)){2}", raw):
        raise SystemExit("Use a stable MAJOR.MINOR.PATCH version.")
    return tuple(map(int, raw.split(".")))

manifest = Path("Cargo.toml")
lock = Path("Cargo.lock")
source = manifest.read_text()
current = version(source)
number = ".".join(map(str, current))
locked = lock.read_text()
entry, = [p for p in tomllib.loads(locked)["package"] if p["name"] == "axiolog"]
if entry["version"] != number:
    raise SystemExit("Cargo.toml and Cargo.lock disagree.")
action = sys.argv[1] if len(sys.argv) > 1 else "show"
if action == "check":
    # Check the pending change, or the most recent commit on a clean checkout.
    base = "HEAD" if git("status", "--porcelain") else "HEAD^"
    if current <= version(git("show", base + ":Cargo.toml")):
        raise SystemExit("Increase the package version with just bump patch, minor or major.")
elif action in ("major", "minor", "patch"):
    index = ("major", "minor", "patch").index(action)
    next_version = (*current[:index], current[index] + 1, *([0] * (2-index)))
    new = ".".join(map(str, next_version))
    before = f'version = "{number}"'
    after = f'version = "{new}"'
    key = 'name = "axiolog"\n'
    if before not in source or key + before not in locked:
        raise SystemExit("Unexpected package metadata layout.")
    manifest.write_text(source.replace(before, after, 1))
    lock.write_text(locked.replace(key + before, key + after, 1))
    number = new
elif action != "show":
    raise SystemExit("Choose patch, minor or major.")
print(number)
