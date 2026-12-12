#!/usr/bin/env python3
"""Validate the generated architecture context and the paths used by agents."""

import argparse
import sys
from pathlib import Path
from typing import Dict, List, Tuple

try:
    import yaml
except ImportError:  # pragma: no cover - exercised by the fixture's skip path
    print(
        "ERROR: PyYAML is not importable by python3 (apt package: python3-yaml).",
        file=sys.stderr,
    )
    sys.exit(2)


sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
from generate_llm_context import generate


class LLMContextValidator:
    """Validates LLM understanding of the codebase context and its drift."""

    def __init__(self, repo_root: Path):
        self.repo_root = repo_root
        self.context_file = repo_root / "docs" / "architecture" / "context.yaml"
        if not self.context_file.is_file():
            print(f"ERROR: {self.context_file} is missing.", file=sys.stderr)
            sys.exit(2)
        self.context = generate(repo_root)
        self.results: List[Tuple[str, bool, str]] = []

    def _key_file_paths(self) -> List[str]:
        paths: List[str] = []

        def walk(node):
            if isinstance(node, dict):
                if "path" in node and isinstance(node["path"], str):
                    paths.append(node["path"])
                else:
                    for value in node.values():
                        walk(value)
            elif isinstance(node, list):
                for item in node:
                    walk(item)

        walk(self.context.get("key_files", {}))
        return paths

    def _record(self, name: str, ok: bool, message: str) -> bool:
        self.results.append((name, ok, message))
        return ok

    # -- structural tests (LLM understanding) ----------------------------
    def test_constraint_retrieval(self) -> bool:
        hard = self.context["constraints"]["hard"]
        constraint = next((c for c in hard if c["name"] == "max_loc_per_file"), None)
        if constraint and constraint["value"] == 500:
            return self._record("Constraint Retrieval", True, "Found max_loc_per_file = 500")
        return self._record("Constraint Retrieval", False, "Could not find LOC constraint")

    def test_database_requirement(self) -> bool:
        hard = self.context["constraints"]["hard"]
        constraint = next((c for c in hard if c["name"] == "database_libsql"), None)
        if constraint and constraint.get("value") == "libsql":
            forbidden = constraint.get("forbidden", "")
            return self._record(
                "Database Requirement", True,
                f"Must use {constraint['value']}, never {forbidden}",
            )
        return self._record("Database Requirement", False, "Could not find database constraint")

    def test_validation_script(self) -> bool:
        script = self.context["validation"]["script"]
        gates = len(self.context["validation"]["gates"])
        if script == "scripts/validate.sh" and gates >= 5:
            return self._record("Validation Script", True, f"Script: {script}, Gates: {gates}")
        return self._record(
            "Validation Script", False, f"Unexpected: {script} with {gates} gates"
        )

    def test_performance_targets(self) -> bool:
        targets = self.context["validation"]["performance_targets"]
        target = next((t for t in targets if t["name"] == "reservoir_step_50k"), None)
        if target and target["target"] == "< 100μs":
            return self._record("Performance Targets", True, f"reservoir_step_50k: {target['target']}")
        return self._record("Performance Targets", False, "Could not find reservoir target")

    def test_wasm_gating(self) -> bool:
        hard = self.context["constraints"]["hard"]
        constraint = next((c for c in hard if c["name"] == "wasm_threading"), None)
        if constraint and '#[cfg(not(target_arch = "wasm32"))]' in constraint.get("gate", ""):
            return self._record("WASM Gating", True, f"Gate: {constraint['gate']}")
        return self._record("WASM Gating", False, "Could not find WASM constraint")

    def test_workflow_steps(self) -> bool:
        loop = self.context["workflow"]["learning_loop"]
        if len(loop) == 5:
            steps = [s["action"] for s in loop]
            return self._record("Workflow Steps", True, f"Found {len(steps)} steps")
        return self._record(
            "Workflow Steps", False, f"Expected 5 steps, found {len(loop)}"
        )

    def test_data_flow(self) -> bool:
        flows = self.context["data_flow"]["flows"]
        flow = next((f for f in flows if f["name"] == "concept_injection"), None)
        if flow and len(flow["steps"]) >= 3:
            return self._record(
                "Data Flow", True, f"Concept injection has {len(flow['steps'])} steps"
            )
        return self._record("Data Flow", False, "Could not find concept injection flow")

    # -- drift tests (live sources) --------------------------------------
    def test_module_files(self) -> bool:
        modules = self.context["architecture"]["modules"]
        missing = [
            f"{m['name']}:{m['file']}"
            for m in modules
            if not (self.repo_root / m["file"]).is_file()
        ]
        if missing:
            return self._record("Module Files", False, "Missing: " + ", ".join(missing))
        return self._record(
            "Module Files", True, f"All {len(modules)} module paths exist"
        )

    def test_key_files(self) -> bool:
        # `.exists()` accepts a directory, so `plans/adr/` sat in a list of files
        # for months (#1076) and every reader of this gate inherited a
        # pseudo-entry. The invariant is "a readable file", so check that.
        paths = self._key_file_paths()
        not_files = [p for p in paths if not (self.repo_root / p).is_file()]
        if not_files:
            return self._record("Key Files", False, "Not files: " + ", ".join(not_files))
        return self._record("Key Files", True, f"All {len(paths)} key-file paths are files")

    # -- runner ----------------------------------------------------------
    def run_all_tests(self) -> Dict[str, object]:
        tests = [
            self.test_constraint_retrieval,
            self.test_database_requirement,
            self.test_validation_script,
            self.test_performance_targets,
            self.test_wasm_gating,
            self.test_workflow_steps,
            self.test_data_flow,
            self.test_module_files,
            self.test_key_files,
        ]
        passed = sum(1 for test in tests if test())
        total = len(tests)
        return {
            "total": total,
            "passed": passed,
            "failed": total - passed,
            "score": (passed / total) * 100,
            "results": self.results,
        }

    @staticmethod
    def print_report(results: Dict[str, object]) -> bool:
        print("=" * 70)
        print("LLM CONTEXT UNDERSTANDING VALIDATION")
        print("=" * 70)
        print()
        for test_name, passed, message in results["results"]:
            status = "✓ PASS" if passed else "✗ FAIL"
            print(f"{status:8} | {test_name:25} | {message}")
        print()
        print("-" * 70)
        print(
            f"Results: {results['passed']}/{results['total']} tests passed "
            f"({results['score']:.1f}%)"
        )
        print("-" * 70)
        return results["failed"] == 0


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--repo-root",
        default=str(Path(__file__).resolve().parents[1]),
        help="repository root that holds docs/architecture/context.yaml (default: this repo)",
    )
    args = parser.parse_args()
    repo_root = Path(args.repo_root).resolve()

    print("Validating LLM context understanding and drift...\n")
    try:
        validator = LLMContextValidator(repo_root)
    except (OSError, ValueError, KeyError, TypeError, IndexError, yaml.YAMLError) as exc:
        sys.exit(f"ERROR: {exc}")
    results = validator.run_all_tests()
    success = validator.print_report(results)

    print("\n" + "=" * 70)
    print("CONTEXT FILE STRUCTURE")
    print("=" * 70)
    required_sections = [
        "metadata", "mission", "constraints", "architecture",
        "data_flow", "key_files", "skills", "validation",
        "workflow", "current_status", "guardrails",
    ]
    for section in required_sections:
        if section in validator.context:
            print(f"✓ {section}")
        else:
            print(f"✗ {section} - MISSING")
            success = False

    print("\n" + "=" * 70)
    print("TOKEN EFFICIENCY ANALYSIS")
    print("=" * 70)
    yaml_size = len(yaml.safe_dump(validator.context, sort_keys=False, allow_unicode=True).encode())
    drawio = repo_root / "docs" / "architecture" / "agents-context.drawio"
    agents = repo_root / "AGENTS.md"
    drawio_size = drawio.stat().st_size if drawio.is_file() else 0
    agents_size = agents.stat().st_size if agents.is_file() else 0
    print(f"Generated YAML:  {yaml_size:6} bytes (LLM-optimized)")
    if agents_size:
        print(f"AGENTS.md:       {agents_size:6} bytes (text reference)")
        print(f"\nYAML is {agents_size / yaml_size:.1f}x more compact than AGENTS.md")
    if drawio_size:
        print(f"agents-context.drawio: {drawio_size:6} bytes (visual only)")
        print(f"YAML is {drawio_size / yaml_size:.1f}x more compact than draw.io XML")

    if success:
        print("\n✅ LLM context is drift-free and fully understandable!")
    else:
        print("\n❌ LLM context drifted from live sources (see FAIL rows above)")
    sys.exit(0 if success else 1)


if __name__ == "__main__":
    main()
