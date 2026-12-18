#!/usr/bin/env bash
# Executes the documented commands of the internal-memory skill (issue #1136).
#
# Measured 2026-12-08 on the shipped binary: `.agents/skills/skill-memory-internal/`
# documented operations that could not do what the page claimed.
#   * `probe "load merge overwrite policy"` — `probe` takes a concept id, so the
#     documented recall exited non-zero with `concept '<text>' not found`.
#   * `inject <id> --metadata <json>` alone — without `-t` the CLI stores
#     `--vector-source random` (`src/cli/commands/inject.rs`), so the concept is
#     unreachable by meaning: `query "load merge overwrite policy"` scored it
#     0.000 next to a text-encoded concept's 0.300.
#   * nothing read the database, so an `inject` that reported `created` while
#     writing elsewhere still counted as "operational".
# Prose cannot be reviewed for that: it reads correctly and fails on contact.
# So the page is executed instead — every ```bash block, in order, in one shell,
# against a throwaway database — and then a text query must find what it wrote.
#
# Usage: scripts/test-skill-memory-doc.sh [doc.md ...]
#   No arguments means the skill's own SKILL.md and references/OPERATIONS.md.
#   Exits non-zero if a documented command fails, if the recall probe cannot
#   reach the written concept, or if either deliberate drift still passes.

set -uo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"
SKILL_DIR="${REPO_ROOT}/.agents/skills/skill-memory-internal"
RECALL_PHRASE="load merge overwrite policy"
DOC_CONCEPT="skill::fix::error-resolution::load-merge-overwrite"

CSM_BIN="${CSM_BIN:-${REPO_ROOT}/target/debug/csm}"
if [[ ! -x "${CSM_BIN}" ]]; then
    echo "Error: ${CSM_BIN} not found — run 'cargo build -p chaotic_semantic_memory --bin csm' first" >&2
    exit 1
fi

WORK="$(mktemp -d)"
trap 'rm -rf "${WORK}"' EXIT

RUNS=0
FAILED=0
ok() { RUNS=$((RUNS + 1)); echo "  ok: $1"; }
no() { RUNS=$((RUNS + 1)); FAILED=$((FAILED + 1)); echo "  FAIL: $1"; }

# Print a runnable script for the given pages: every fenced bash block in order,
# `csm` bound to the built binary, and the database pointed at $1 so the gate
# never touches the real `.agents/csm-memory/skill-memory.db`.
render() {
    local db="$1"
    shift
    local doc
    echo 'set -euo pipefail'
    for doc in "$@"; do
        printf 'echo "---- %s"\n' "${doc##*/}"
        # shellcheck disable=SC2016  # single quotes are the point: this rewrites the page
        awk '/^```bash$/ { inside = 1; next } /^```$/ { inside = 0; next } inside' "${doc}" |
            sed -e "s#^csm #${CSM_BIN} #" \
                -e "s#^export CSM_MEMORY_DB=.*#export CSM_MEMORY_DB=\"${db}\"#"
    done
}

# `query` is hybrid by default, so a keyword match on the metadata hides a
# random vector: measured 0.300 hybrid for BOTH forms on 2026-12-08.
# `--semantic-only` asks the vector alone, and a random-vector concept is put in
# the same database as the baseline, because the absolute score depends on the
# encoder: measured 0.082-0.108 for the page's concepts against 0.011 for the
# sentinel. Requiring 3x the sentinel keeps the assertion meaningful when the
# encoder changes and still fails the metadata-only form outright.
SENTINEL="skill::internal::sentinel::random-vector"

assert_recall() {
    local db="$1"
    local out
    out="${WORK}/query-$(basename "${db}").json"
    "${CSM_BIN}" --database "${db}" inject "${SENTINEL}" \
        --metadata '{"operation":"sentinel","context":"random-vector baseline"}' \
        --output-format quiet > /dev/null 2>&1
    # `--confidence-floor 0` and a separate stderr file, both deliberately: the advisory notice
    # (ADR-0109) goes to stderr, and merging it into a file that is then parsed as JSON is how a
    # correct score turns into a JSONDecodeError. This case measures the raw ranking, so it asks
    # for the unjudged output.
    if ! "${CSM_BIN}" --database "${db}" query "${RECALL_PHRASE}" -k 10 --semantic-only \
            --confidence-floor 0 --output-format json > "${out}" 2>"${WORK}/recall.err"; then
        echo "recall query exited non-zero: $(tail -2 "${WORK}/recall.err")"
        return 1
    fi
    python3 -c '
import json, sys

sentinel_id = sys.argv[2]
rows = [r for r in json.load(open(sys.argv[1])) if r.get("concept_id") != sentinel_id]
scores = {r["concept_id"]: r.get("score", 0.0) for r in json.load(open(sys.argv[1]))}
sentinel = scores.get(sentinel_id, 0.0)
if not rows:
    raise SystemExit("recall query returned nothing but the sentinel")
top = max(rows, key=lambda r: r.get("score", 0.0))
score = top.get("score", 0.0)
floor = max(0.04, 3 * sentinel)
if score < floor:
    raise SystemExit(
        "%.3f for %s is not above the random-vector baseline (sentinel %.3f, "
        "floor %.3f): the page stored a vector that cannot be recalled by "
        "meaning (missing -t)" % (score, top.get("concept_id"), sentinel, floor)
    )
print("%s at %.3f vs sentinel %.3f" % (top.get("concept_id"), score, sentinel))
' "${out}" "${SENTINEL}"
}

docs=("$@")
if [[ "${#docs[@]}" -eq 0 ]]; then
    docs=("${SKILL_DIR}/SKILL.md" "${SKILL_DIR}/references/OPERATIONS.md")
fi
for doc in "${docs[@]}"; do
    if [[ ! -f "${doc}" ]]; then
        echo "Error: ${doc} not found" >&2
        exit 1
    fi
done

commands="$(render "${WORK}/unused.db" "${docs[@]}" | grep -c "^${CSM_BIN} ")"
if [[ "${commands}" -ge 3 ]]; then
    ok "extracted ${commands} documented command(s) from ${#docs[@]} page(s)"
else
    no "only ${commands} documented command(s) found — the extractor or the pages are broken"
    echo "skill-memory doc fixture: ${RUNS} case(s), ${FAILED} failure(s)"
    exit 1
fi

# 1. The page must run against a real database.
db="${WORK}/skill-memory.db"
render "${db}" "${docs[@]}" > "${WORK}/doc.sh"
if doc_output="$(bash "${WORK}/doc.sh" 2>&1)"; then
    ok "every documented block runs"
else
    no "a documented command failed"
    printf '%s\n' "${doc_output}" | tail -15
fi

# 2. Recall must reach what the page wrote, by meaning.
if recall="$(assert_recall "${db}")"; then
    ok "text recall reaches the written concept (${recall})"
else
    no "text recall does not reach the written concept: ${recall}"
fi

# 3. Persistence at database level, and the page's own ids are the ones stored.
stats_out="$("${CSM_BIN}" --database "${db}" stats 2>&1)"
count="$(printf '%s\n' "${stats_out}" | sed -n 's/^Concept count: \([0-9]*\).*/\1/p')"
if [[ -n "${count}" && "${count}" -ge 3 ]]; then
    ok "stats reports ${count} concept(s) in the redirected database"
else
    no "stats does not see the documented writes: ${stats_out}"
fi
if "${CSM_BIN}" --database "${db}" get "${DOC_CONCEPT}" --output-format json > "${WORK}/get.json" 2>&1; then
    ok "the page's documented id ${DOC_CONCEPT} exists"
else
    no "the documented id ${DOC_CONCEPT} is missing: $(tail -2 "${WORK}/get.json")"
fi

# 3b. The confidence contract (ADR-0109). Measured 2026-12-17: a correct
#     paraphrase (0.054-0.058) and an unrelated concept (0.057-0.082) score
#     alike, so the CLI must not present a below-floor score as a match. The
#     notice is advisory: it never removes a row, which is what keeps the
#     measurement above available.
note_for() {
    local db="$1" text="$2"
    "${CSM_BIN}" --database "${db}" query "${text}" -k 5 --semantic-only \
        --output-format json > /dev/null 2>"${WORK}/note.txt"
    cat "${WORK}/note.txt"
}
verbatim_note="$(note_for "${db}" "load_merge skips a conflicting on-disk entry instead of overwriting it")"
if [[ -z "${verbatim_note}" ]]; then
    ok "a verbatim query is not flagged low confidence"
elif [[ "${verbatim_note}" == *"low confidence"* ]]; then
    no "a verbatim query was flagged low confidence: ${verbatim_note}"
else
    # Any other stderr means the probe itself is broken, not that the contract held.
    no "the verbatim probe wrote unexpected stderr: ${verbatim_note}"
fi
paraphrase_note="$(note_for "${db}" "what happens when a merge would overwrite a file that already exists on disk")"
if [[ "${paraphrase_note}" == *"low confidence"* ]]; then
    ok "a paraphrase is reported low confidence"
else
    no "a paraphrase passed silently, so a lexical score can still look like evidence: ${paraphrase_note}"
fi
if "${CSM_BIN}" --database "${db}" query "what happens when a merge would overwrite a file" \
        -k 5 --semantic-only --confidence-floor 0 --output-format json > /dev/null 2>"${WORK}/note0.txt" \
        && [[ ! -s "${WORK}/note0.txt" ]]; then
    ok "--confidence-floor 0 silences the notice"
else
    no "--confidence-floor 0 did not silence the notice: $(cat "${WORK}/note0.txt")"
fi

# 3c. The page must not promise meaning again. The whole defect was prose that
#     read correctly and failed on contact, so the claim itself is a fixture case.
if grep -Eqi "recall by meaning|vector carries the meaning" "${docs[@]}"; then
    no "a page still claims semantic recall by meaning (ADR-0109 measured otherwise)"
else
    ok "no page claims recall by meaning"
fi

# 4. Negative control A: `probe "<phrase>"` — the recall bug the page shipped
#    with. Rewrite `query` recall back into it and require a non-zero exit.
drifted="${WORK}/drift-a/SKILL.md"
mkdir -p "$(dirname "${drifted}")"
# shellcheck disable=SC2016  # the literal `$CSM_MEMORY_DB` is what the page contains
sed 's#^csm \(--database "$CSM_MEMORY_DB"\) query#csm \1 probe#' "${docs[0]}" > "${drifted}"
if grep -q "probe \"${RECALL_PHRASE}\"" "${drifted}"; then
    render "${WORK}/drift-a.db" "${drifted}" > "${WORK}/drift-a.sh"
    if bash "${WORK}/drift-a.sh" > "${WORK}/drift-a.log" 2>&1; then
        no "a page using probe(\"<phrase>\") passed — the gate cannot see that drift"
    else
        ok "a page using probe(\"<phrase>\") fails the gate"
    fi
else
    no "control A rewrote nothing — its negative control is dead"
fi

# 5. Negative control B: writing metadata without the observation, i.e. the
#    page that loses semantic recall while every command still exits 0.
dropped="${WORK}/drift-b/SKILL.md"
mkdir -p "$(dirname "${dropped}")"
sed -e 's#--vector-source text##' \
    -e 's#^  -t ".*" \\$##' \
    -e 's# -t "[^"]*"##' \
    -e '/^[[:space:]]*$/d' "${docs[@]}" > "${dropped}"
render "${WORK}/drift-b.db" "${dropped}" > "${WORK}/drift-b.sh"
if grep -q ' -t ' "${WORK}/drift-b.sh"; then
    no "control B left a -t in place — its negative control is dead"
elif ! bash "${WORK}/drift-b.sh" > "${WORK}/drift-b.log" 2>&1; then
    no "control B's command form no longer runs, so it tests nothing: $(tail -3 "${WORK}/drift-b.log")"
elif assert_recall "${WORK}/drift-b.db" > /dev/null 2>&1; then
    no "a page without -t still recalls by meaning — the recall assertion is blind"
else
    ok "a page without -t fails the recall assertion"
fi

echo
echo "----"
echo "skill-memory doc fixture: ${RUNS} case(s), ${FAILED} failure(s)"
[[ "${FAILED}" -eq 0 ]]
