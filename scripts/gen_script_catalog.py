#!/usr/bin/env python3
"""Generate a static owner/purpose/mutation inventory for repository scripts."""

from __future__ import annotations

import argparse
import pathlib
import re
import tempfile

FILE_MUTATION = re.compile(
    r"(?:\b(?:rm|mv|cp|mkdir|touch|install|truncate)\b|"
    r"\b(?:write_text|write_bytes|unlink|rmtree|replace)\s*\(|"
    r"\bsed\s+-i\b|\bcargo\s+(?:fmt|fix)\b|(?:>>?|\|\s*tee\b))"
)
LOCAL_GIT = re.compile(
    r"\bgit\s+(?:add|commit|checkout|switch|branch|reset|restore|clean|"
    r"stash|merge|rebase|tag)\b"
)
REMOTE_MUTATION = re.compile(
    r"\bgit\s+(?:push|pull)\b|\bgh\s+(?:pr|issue)\s+"
    r"(?:create|close|merge|comment|edit)\b|\bgh\s+api\b.*(?:-X|--method)\s+"
    r"(?:POST|PATCH|DELETE)|\bnpm\s+publish\b|\bcargo\s+publish\b"
)
SCRIPT_SUFFIXES = {".py", ".sh"}


def purpose(path: pathlib.Path) -> str:
    """Return the first non-generic description from the script header."""
    lines = path.read_text(encoding="utf-8", errors="replace").splitlines()[:24]
    for line in lines:
        stripped = line.strip()
        if not stripped or stripped.startswith("#!"):
            continue
        if stripped.startswith("#"):
            description = stripped.lstrip("# ").strip()
            if description and not description.lower().startswith(("usage:", "why:", "what:")):
                return description
            continue
        if stripped.startswith(('"""', "'''")):
            description = stripped[3:].strip().strip('"\'')
            if description:
                return description
        break
    return "No purpose header"


def owner(path: pathlib.Path) -> str:
    parts = path.parts
    if len(parts) > 1 and parts[0] == "scripts" and parts[1] == "lib":
        return "shared script library"
    if len(parts) > 2 and parts[0] == "scripts":
        return f"{parts[1]} maintainers"
    return "repository automation"


def callers(root: pathlib.Path, script: pathlib.Path) -> list[str]:
    """Files in the scanned trees that *name* this script.

    A match is a substring of the file's text, so this is "names", not "executes":
    a script mentioned only in an error message counts as a caller (measured on
    `scripts/validate.sh`, which names `setup-skills.sh` in a hint it prints).

    Suffixless files are scanned because that is what a git hook looks like:
    `.githooks/pre-commit` has no suffix and was invisible here, so
    `scripts/validate-skills.sh` was catalogued `operator-only (no caller/fixture
    detected)` while the hook ran it and blocked commits (issue #1169, measured
    2026-12-17). Files with an unrelated suffix are still skipped, so a stray
    `notes.md` cannot become a caller.
    """
    rel = script.relative_to(root).as_posix()
    sources = [root / ".github" / "workflows", root / ".githooks", root / "scripts"]
    allowed_suffixes = SCRIPT_SUFFIXES | {".yml", ".yaml"}
    found: set[str] = set()
    for directory in sources:
        if not directory.exists():
            continue
        for candidate in directory.rglob("*"):
            if not candidate.is_file() or candidate == script:
                continue
            # The scan walks the working tree, not git, so tool-generated junk is
            # visible to it even when it is gitignored — and widening the scan to
            # suffixless files made that matter: `pytest` leaves
            # `scripts/.pytest_cache/v/cache/nodeids` (suffixless, ignored by the
            # `*` .gitignore pytest writes itself), which was recorded as a caller of
            # the catalog fixture's own row in a committed catalog and redded the
            # `lint` job, because CI regenerates the file without that cache (measured
            # on PR #1172). A repo enumeration must not depend on what a local tool
            # left behind, so cache and venv directories are skipped by name.
            if any(part.startswith(".") or part == "__pycache__" for part in candidate.relative_to(directory).parts):
                continue
            if candidate.suffix and candidate.suffix not in allowed_suffixes:
                continue
            if candidate.name.startswith("test-"):
                continue
            text = candidate.read_text(encoding="utf-8", errors="replace")
            if rel in text or script.name in text:
                found.add(candidate.relative_to(root).as_posix())
    return sorted(found)


def fixture_for(root: pathlib.Path, script: pathlib.Path) -> str:
    if script.name.startswith("test-"):
        return "self (test script)"
    stem = script.stem
    stems = [stem]
    for source, replacement in (("_", "-"), ("-", "_")):
        variant = stem.replace(source, replacement)
        if variant not in stems:
            stems.append(variant)

    for candidate_stem in stems:
        candidates = [
            root / "scripts" / f"test-{candidate_stem}.sh",
            root / "scripts" / f"test-{candidate_stem}.py",
            script.with_name(f"test-{candidate_stem}{script.suffix}"),
        ]
        for candidate in candidates:
            if candidate.is_file():
                return candidate.relative_to(root).as_posix()
    return "none found"


OPERATOR_ONLY_STATUS = "operator-only (no caller/fixture detected)"
WIRING_EXCEPTIONS_PATH = pathlib.Path("scripts") / "SCRIPT_WIRING.md"


def status_of(script_callers: list[str], fixture: str, is_test: bool) -> str:
    if is_test:
        return "test fixture"
    if script_callers and fixture != "none found":
        return "called + fixture"
    if script_callers:
        return "called; no fixture"
    if fixture != "none found":
        return "operator; fixture present"
    return OPERATOR_ONLY_STATUS


def wiring_exceptions(root: pathlib.Path) -> dict[str, str]:
    r"""Parse the reviewed assertions table (scripts/SCRIPT_WIRING.md).

    Each row is a markdown table line naming the script and the evidence for
    its operator wiring; the evidence text must cite where the wiring is
    documented (doc, skill, or fixture) so the claim can be re-derived,
    matching the caller-detection in `callers()`.
    """
    path = root / WIRING_EXCEPTIONS_PATH
    if not path.is_file():
        return {}
    out: dict[str, str] = {}
    for line in path.read_text(encoding="utf-8").splitlines():
        columns = [column.strip() for column in line.split("|")]
        if len(columns) < 3:
            continue
        script, evidence = columns[1].strip("`").strip(), columns[2]
        if not script or script.startswith("-") or script == "Script" or not evidence or evidence.startswith("-"):
            continue
        out[script] = evidence
    return out


def wiring_violations(root: pathlib.Path) -> list[str]:
    """Referenced-by assertion: every scripts/ entry is wired or asserted.

    Fails closed in both directions (issue #1069): an operator-only script
    without a SCRIPT_WIRING.md row is an orphan, and an assertion row whose
    script is wired (or missing) is stale — both keep the catalog honest
    about what still exists and why.
    """
    asserted = wiring_exceptions(root)
    violations: list[str] = []
    for script in sorted(
        path
        for path in (root / "scripts").rglob("*")
        if path.is_file() and path.suffix in SCRIPT_SUFFIXES
    ):
        rel = script.relative_to(root).as_posix()
        status = status_of(callers(root, script), fixture_for(root, script), script.name.startswith("test-"))
        if status == OPERATOR_ONLY_STATUS and rel not in asserted:
            violations.append(
                f"orphaned script (no caller, fixture, or scripts/SCRIPT_WIRING.md assertion): {rel}"
            )
        if status != OPERATOR_ONLY_STATUS and rel in asserted:
            violations.append(f"stale assertion (script is wired or fixtured; remove the SCRIPT_WIRING.md row): {rel}")
    for rel in asserted:
        if not (root / rel).is_file():
            violations.append(f"stale assertion (script no longer exists; remove the SCRIPT_WIRING.md row): {rel}")
    return violations


def mutation_labels(text: str) -> tuple[str, str]:
    files = "detected" if FILE_MUTATION.search(text) else "none detected"
    local = bool(LOCAL_GIT.search(text))
    remote = bool(REMOTE_MUTATION.search(text))
    git = "local + remote" if local and remote else "remote" if remote else "local" if local else "none detected"
    return files, git


def render(root: pathlib.Path) -> str:
    scripts = sorted(
        path
        for path in (root / "scripts").rglob("*")
        if path.is_file() and path.suffix in SCRIPT_SUFFIXES
    )
    rows: list[str] = []
    for script in scripts:
        text = script.read_text(encoding="utf-8", errors="replace")
        script_callers = callers(root, script)
        fixture = fixture_for(root, script)
        status = status_of(script_callers, fixture, script.name.startswith("test-"))
        file_mutation, git_mutation = mutation_labels(text)
        caller_text = ", ".join(f"`{item}`" for item in script_callers) or "none detected"
        rows.append(
            f"| `{script.relative_to(root).as_posix()}` | {owner(script.relative_to(root))} | "
            f"{purpose(script)} | {file_mutation} | {git_mutation} | {caller_text} | "
            f"{fixture} | {status} |"
        )
    return "\n".join(
        [
            "# Script catalog",
            "",
            "Generated by `scripts/gen_script_catalog.py`; run `scripts/check-script-catalog.sh` to check drift.",
            "Mutation and caller columns are static indicators, not proof of runtime behavior; review the script before execution.",
            "A caller is any scanned file that *names* the script (substring match, suffixless hooks included), not proof that it executes it.",
            "`operator-only` means no caller or paired fixture was detected, not that the script is safe or obsolete.",
            "`operator-only` scripts must carry a reviewed assertion in `scripts/SCRIPT_WIRING.md` (evidence: a document, skill, or fixture that names them); `check-script-catalog.sh` fails on an unasserted orphan or on a stale assertion row.",
            "",
            "| Script | Owner | Purpose header | File mutation | Git/remote mutation | Live caller detected | Fixture | Status |",
            "|---|---|---|---|---|---|---|---|",
            *rows,
            "",
        ]
    )


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--root", type=pathlib.Path, default=pathlib.Path(__file__).resolve().parent.parent)
    parser.add_argument("--out", type=pathlib.Path)
    parser.add_argument(
        "--check",
        action="store_true",
        help="referenced-by assertion: fail on orphaned or stale-asserted scripts/ entries",
    )
    args = parser.parse_args()
    root = args.root.resolve()
    if args.check:
        violations = wiring_violations(root)
        for violation in violations:
            print(violation)
        if violations:
            print(
                "script wiring assertions failed: every scripts/ entry needs a caller, "
                "a fixture, or a scripts/SCRIPT_WIRING.md row that still matches reality."
            )
            return 1
        print("script wiring referenced-by assertions: pass")
        return 0
    output = args.out or root / "scripts" / "SCRIPT_CATALOG.md"
    content = render(root)
    output.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.NamedTemporaryFile("w", encoding="utf-8", dir=output.parent, delete=False) as stream:
        stream.write(content)
        temp_path = pathlib.Path(stream.name)
    temp_path.replace(output)
    print(f"wrote {output.relative_to(root) if output.is_relative_to(root) else output}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
