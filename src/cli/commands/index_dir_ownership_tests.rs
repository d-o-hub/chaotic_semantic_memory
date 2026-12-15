#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
use super::*;
use crate::singularity::Concept;
use std::collections::HashMap;

fn concept(id: &str, metadata: &[(&str, &str)]) -> Concept {
    let mut map = HashMap::new();
    for (key, value) in metadata {
        map.insert(
            (*key).to_string(),
            serde_json::Value::String(value.to_string()),
        );
    }
    Concept {
        id: id.to_string(),
        metadata: map,
        ..Concept::default()
    }
}

fn sources(paths: &[&str]) -> HashSet<String> {
    paths.iter().map(|path| (*path).to_string()).collect()
}

#[test]
fn legacy_chunk_path_peels_level_and_index_off_the_right() {
    assert_eq!(legacy_chunk_path("md:docs/a.md:2:0"), Some("docs/a.md"));
    assert_eq!(
        legacy_chunk_path("md:docs/a:b.md:3:12"),
        Some("docs/a:b.md")
    );
    assert_eq!(legacy_chunk_path("manual:1"), None);
    assert_eq!(legacy_chunk_path("md:docs/a.md"), None);
    assert_eq!(legacy_chunk_path("md:docs/a.md:2"), None);
    assert_eq!(legacy_chunk_path("md:docs/a.md:level:0"), None);
    assert_eq!(legacy_chunk_path("md:docs/a.md:2:index"), None);
    assert_eq!(legacy_chunk_path("md::2:0"), None);
}

#[test]
fn owned_records_need_a_producer_marker_or_a_matching_legacy_id() {
    let declared = "scope-a";
    assert!(is_owned_chunk(
        &concept(
            "md:docs/a.md:2:0",
            &[("producer", PRODUCER_INDEX_DIR), ("source", "docs/a.md")]
        ),
        declared
    ));
    assert!(is_owned_chunk(
        &concept(
            "md:docs/a.md:2:0",
            &[("source", "docs/a.md"), ("scope", declared)]
        ),
        declared
    ));
    assert!(
        is_owned_chunk(
            &concept("md:docs/a.md:2:0", &[("path", "docs/a.md")]),
            declared
        ),
        "the legacy `path` key is the same evidence as `source`"
    );
    assert!(
        !is_owned_chunk(&concept("manual:1", &[("source", "docs/a.md")]), declared),
        "a record with a source path but no producer marker is not index-dir's"
    );
    assert!(
        !is_owned_chunk(
            &concept(
                "md:docs/a.md:2:0",
                &[("source", "docs/other.md"), ("scope", declared)]
            ),
            declared
        ),
        "an id whose embedded path disagrees with its own metadata is ambiguous"
    );
}

#[test]
fn an_explicit_scope_mismatch_vetoes_deletion() {
    let owned = [("producer", PRODUCER_INDEX_DIR), ("source", "docs/a.md")];
    assert!(is_owned_chunk(
        &concept(
            "md:docs/a.md:2:0",
            &[owned[0], owned[1], ("scope", "scope-a")]
        ),
        "scope-a"
    ));
    assert!(
        !is_owned_chunk(
            &concept(
                "md:docs/a.md:2:0",
                &[owned[0], owned[1], ("scope", "scope-b")]
            ),
            "scope-a"
        ),
        "another explicit scope keeps its records even when the path matches"
    );
    assert!(
        is_owned_chunk(&concept("md:docs/a.md:2:0", &owned), "scope-a"),
        "a legacy record without a scope claim is not an explicit mismatch"
    );
}

#[test]
fn obsolete_chunks_follow_the_file_and_the_glob() {
    let active = sources(&["docs/a.md"]);
    let new_ids = sources(&["md:docs/a.md:2:0"]);
    let globs = vec![glob::Pattern::new("docs/*.md").unwrap()];

    assert!(is_obsolete_chunk(
        "md:docs/a.md:2:1",
        Some("docs/a.md"),
        &active,
        &new_ids,
        &globs
    ));
    assert!(!is_obsolete_chunk(
        "md:docs/a.md:2:0",
        Some("docs/a.md"),
        &active,
        &new_ids,
        &globs
    ));
    assert!(is_obsolete_chunk(
        "md:docs/gone.md:2:0",
        Some("docs/gone.md"),
        &active,
        &new_ids,
        &globs
    ));
    assert!(
        !is_obsolete_chunk(
            "md:docs/gone.txt:2:0",
            Some("docs/gone.txt"),
            &active,
            &new_ids,
            &globs
        ),
        "a path no glob claims is outside this run"
    );
    assert!(!is_obsolete_chunk(
        "manual:1", None, &active, &new_ids, &globs
    ));
}
