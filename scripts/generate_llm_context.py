"""Generate architecture context with metrics from the current checkout."""
import argparse
import re
import sys
from pathlib import Path

import yaml

from lib.rust_inventory import entries_for, rust_files, test_layers


def read_template(root):
    path = root / "docs/architecture/context.yaml"
    context = yaml.safe_load(path.read_text(encoding="utf-8"))
    skills = context["skills"]
    if ("current_status" in context or {"categories", "total_count"} & skills.keys()
            or any("count" in a for a in context["key_files"]["adrs"])):
        raise ValueError("remove generated counters from context.yaml")
    return context


def loc_limit(context):
    limits = [c["value"] for c in context["constraints"]["hard"] if c["name"] == "max_loc_per_file"]
    if len(limits) != 1 or type(limits[0]) is not int or limits[0] <= 0:
        raise ValueError("expected one positive integer max_loc_per_file")
    return limits[0]


def generate(root):
    context = read_template(root)
    limit = loc_limit(context)
    state = (root / "plans/GOAP_STATE.md").read_text(encoding="utf-8")
    waves = re.findall(r"^  active_wave:[ \t]*(\d+)[ \t]*(?:#.*)?$", state, re.M)
    if len(waves) != 1:
        raise ValueError("expected one numeric active_wave in GOAP_STATE.md")
    obsolete = (
        "tests_count", "tests_passing", "skills_count", "adr_registry_count",
        "adr_disk_count", "integration_test_files", "loc_gate_verified",
    )
    if re.search(r"^  (" + "|".join(obsolete) + "):", state, re.M):
        raise ValueError("remove stored inventory and pass flags from GOAP_STATE.md")

    skills = context["skills"]
    catalog = (root / skills["catalog"]).read_text(encoding="utf-8")
    categories = {}
    for name, count in re.findall(r"^## (.+?) \((\d+)\)[ \t]*$", catalog, re.M):
        key = name.strip().lower()
        if key in categories:
            raise ValueError(f"duplicate skill category {key}")
        categories[key] = int(count)
    total = sum(p.is_file() for p in (root / ".agents/skills").rglob("SKILL.md"))
    if not total or sum(categories.values()) != total:
        raise ValueError(f"catalog totals {sum(categories.values())} skills, found {total}")
    skills["total_count"] = total
    skills["categories"] = [{"name": k, "count": n} for k, n in categories.items()]

    adrs = [p for p in (root / "plans/adr").glob("*.md") if p.is_file()]
    if not adrs:
        raise ValueError("missing ADR files")
    ids = {
        path.name[:4]
        for folder in ("plans/adr", "docs/adr")
        for path in (root / folder).glob("????-*.md")
        if path.is_file() and path.name[:4].isdigit()
    }
    registry = (root / "plans/ADR_REGISTRY.md").read_text(encoding="utf-8")
    context["key_files"]["adrs"][0]["count"] = len(adrs)
    if not (root / "src").is_dir():
        raise ValueError("missing src directory")
    files = [p for name in ("src", "crates") for p in rust_files(root / name)]
    if not files:
        raise ValueError("missing Rust sources")
    for path in files:
        with path.open(encoding="utf-8") as source:
            lines = sum(1 for _ in source)
        if lines > limit:
            raise ValueError(f"{path.relative_to(root)} has {lines} lines (limit {limit})")
    layers = test_layers(root)
    context["current_status"] = {
        "active_wave": int(waves[0]),
        "swarm_groups": categories.get("swarm", 0),
        "total_tests": sum(len(entries_for(group)) for group in layers.values()),
        "integration_test_files": len(layers["tests/ (root integration)"]),
        "modules_under_loc_limit": f"{len(files)}/{len(files)}",
        "adr_registry_rows": len(re.findall(r"^\|\s*\d{4}\s*\|", registry, re.M)),
        "adr_unique_ids": len(ids),
    }
    return context


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repo-root", type=Path, default=Path(__file__).resolve().parents[1])
    parser.add_argument("--format", choices=["yaml"], default="yaml")
    parser.add_argument("--loc-limit", action="store_true", help="print the configured limit for CI")
    args = parser.parse_args()
    try:
        if args.loc_limit:
            print(loc_limit(read_template(args.repo_root)))
        else:
            print(yaml.safe_dump(generate(args.repo_root), sort_keys=False, allow_unicode=True), end="")
    except (OSError, ValueError, KeyError, TypeError, IndexError, yaml.YAMLError) as exc:
        sys.exit(f"ERROR: {exc}")


if __name__ == "__main__":
    main()
