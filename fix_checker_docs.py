#!/usr/bin/env python3
"""
fix_checker_docs.py - Fix missing documentation warning in checker

Warning:
  warning: missing documentation for an associated function
    --> crates/checker/src/lib.rs:23:3
     |
  23 |   pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {

Cause:
  Workspace has [workspace.lints.rust] missing_docs = "warn".
  CheckError::new had #[must_use] but no /// doc.

Fix:
  Add /// Create a new checker error. above CheckError::new.
  No #[allow]. No hiding. Idempotent.

Usage:
  python3 fix_checker_docs.py
  python3 fix_checker_docs.py --repo /path/to/entralith
"""
import pathlib
import sys

def find_repo_root(explicit=None):
    if explicit:
        p = pathlib.Path(explicit).resolve()
        if (p / "Cargo.toml").exists():
            return p
        print(f"ERROR: {p} has no Cargo.toml")
        sys.exit(1)
    for base in [pathlib.Path(__file__).resolve().parent, pathlib.Path.cwd()]:
        cur = base
        for _ in range(5):
            if (cur / "Cargo.toml").exists() and (cur / "crates").is_dir():
                return cur
            if cur.parent == cur:
                break
            cur = cur.parent
    print("ERROR: Could not find repo root (Cargo.toml + crates/)")
    sys.exit(1)

def fix_checker(repo: pathlib.Path) -> bool:
    path = repo / "crates" / "checker" / "src" / "lib.rs"
    if not path.exists():
        print(f"ERROR: {path} not found")
        sys.exit(1)
    text = path.read_text(encoding="utf-8")
    if "Create a new checker error" in text:
        print("  checker CheckError::new already documented, skipping")
        return False
    old = "impl CheckError {\n  #[must_use]\n  pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {"
    new = "impl CheckError {\n  /// Create a new checker error.\n  #[must_use]\n  pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {"
    if old not in text:
        print("  WARN: pattern not found, check file manually")
        print("  Expected:")
        print(f"    {old!r}")
        return False
    text = text.replace(old, new, 1)
    path.write_text(text, encoding="utf-8")
    print(f"  FIXED {path.relative_to(repo)}: added /// doc for CheckError::new")
    return True

def main():
    args = sys.argv[1:]
    repo_arg = None
    for i, a in enumerate(args):
        if a == "--repo" and i + 1 < len(args):
            repo_arg = args[i + 1]
    repo = find_repo_root(repo_arg)
    print(f"Repo: {repo}")
    changed = fix_checker(repo)
    if not changed:
        print("Already fixed. Nothing to do.")
        return 0
    print("")
    print("Next:")
    print("  cargo test -p entralith-checker 2>&1 | head -n 50")
    print("  # warning should be gone, no missing documentation for new")
    return 0

if __name__ == "__main__":
    raise SystemExit(main())
