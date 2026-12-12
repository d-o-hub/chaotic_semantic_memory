"""Shared Rust file and test discovery for coverage reports and repository context."""
from __future__ import annotations

import collections
import os
import pathlib
import re

FN_RE = re.compile(r"^\s*(?:pub\s+)?(?:async\s+)?fn\s+(\w+)\s*\(", re.M)
ATTR_RE = re.compile(r"#\[(?:tokio::)?test(?:\s*\([^]]*\))?\]")


def rust_files(directory):
    for path in directory.rglob("*.rs"):
        if "target" in path.relative_to(directory).parts or path.is_symlink():
            continue
        if path.is_file():
            yield path


def test_layers(root):
    crates = root / "crates"
    layers = {
        "tests/ (root integration)": sorted(p for p in (root / "tests").glob("*.rs") if p.is_file()),
        "src/ (root facade)": sorted(rust_files(root / "src")),
        "crates/*/src (owners)": [],
        "crates/*/tests": [],
    }
    for path in sorted(rust_files(crates)):
        # Classify once, relative to the checkout, even under /tmp/src/tests/.
        for part in path.relative_to(crates).parts[1:-1]:
            if part in ("src", "tests"):
                key = "crates/*/src (owners)" if part == "src" else "crates/*/tests"
                layers[key].append(path)
                break
    return layers


def tests_in(path: pathlib.Path) -> list[str]:
    src = path.read_text(encoding="utf-8")
    names: list[str] = []
    lines = src.splitlines()
    for i, line in enumerate(lines):
        if not ATTR_RE.search(line):
            continue
        # the test fn starts on this line or shortly after (other attributes may follow)
        for probe in lines[i : i + 6]:
            match = FN_RE.search(probe)
            if match:
                names.append(match.group(1))
                break
    return names


def entries_for(files):
    return [(path, name) for path in files for name in tests_in(path)]


def report(root):
    layers = test_layers(root)
    by_layer: dict[str, list[tuple[pathlib.Path, str]]] = {}
    for layer, files in layers.items():
        by_layer[layer] = entries_for(files)

    print("layer                        files  tests  unique(file, fn)")
    total = 0
    all_entries: list[tuple[pathlib.Path, str]] = []
    for layer, entries in by_layer.items():
        files = len({p for p, _ in entries}) if entries else len(layers[layer])
        unique = len({(str(p), n) for p, n in entries})
        print(f"{layer:<28} {files:>5}  {len(entries):>5}  {unique:>5}")
        total += len(entries)
        all_entries.extend(entries)

    unique_total = len({(str(p), n) for p, n in all_entries})
    print(f"{'TOTAL':<28} {'':>5}  {total:>5}  {unique_total:>5}")
    print()

    names = collections.defaultdict(set)
    for path, name in all_entries:
        names[name].add(str(path))
    shared = {n: paths for n, paths in names.items() if len(paths) > 1}
    print(f"distinct test names: {len(names)}; names present in more than one file: {len(shared)}")
    if shared:
        print("(same name in two files is a duplicate *lead*, not proof — compare the bodies)")
        # Print every lead. A `[:10]` slice here let the header claim 12 shared names
        # while the listing showed 10, and the two cut rows were invisible (#1075);
        # the inventory fixture asserts the two agree.
        for name, paths in sorted(shared.items()):
            print(f"  {name}: {', '.join(sorted(paths))}")


if __name__ == "__main__":
    report(pathlib.Path(os.environ.get("COVERAGE_INVENTORY_ROOT", ".")))
