use repopilot::fixture::sample_index;
use repopilot::models::{FileEdit, PatchProposal};
use repopilot::patch::{apply_edit, diff_preview, validate_path, validate_proposal};
use repopilot::plan::build_plan;
use repopilot::review::review_checklist;
use repopilot::testsel::{mentions_identifier, select_tests};

#[test]
fn plan_is_complete_with_steps_tests_and_risks() {
    let index = sample_index();
    let plan = build_plan(&index, "refund_payment rejects a partial refund").unwrap();
    assert_eq!(plan.completeness(), 1.0);
    assert_eq!(plan.steps.len(), 5);
    assert_eq!(plan.selected_tests, vec!["tests/payments_tests.rs".to_string()]);
    assert!(!plan.risks.is_empty());
    assert!(build_plan(&index, "   ").is_err());
}

#[test]
fn test_selection_by_symbol_import_and_stem() {
    let index = sample_index();
    assert_eq!(
        select_tests(&index, &["src/auth.rs".to_string()]),
        vec!["tests/auth_tests.rs".to_string()]
    );
    assert_eq!(
        select_tests(&index, &["src/pricing.rs".to_string()]),
        vec!["tests/cart_tests.rs".to_string()]
    );
    assert!(select_tests(&index, &["src/notify.rs".to_string()]).is_empty());
    assert!(select_tests(&index, &["src/missing.rs".to_string()]).is_empty());
}

#[test]
fn identifier_mentions_respect_boundaries() {
    assert!(mentions_identifier("call refund_payment(x)", "refund_payment"));
    assert!(!mentions_identifier("call refund_payment(x)", "refund"));
    assert!(!mentions_identifier("xrefund_payment", "refund_payment"));
    assert!(!mentions_identifier("", "refund"));
}

#[test]
fn path_validation_rejects_escapes() {
    assert!(validate_path("src/payments.rs").is_ok());
    assert!(validate_path("../secret.txt").is_err());
    assert!(validate_path("/etc/passwd").is_err());
    assert!(validate_path("src/../secret").is_err());
    assert!(validate_path("src\\payments.rs").is_err());
    assert!(validate_path("").is_err());
}

fn proposal(edits: Vec<FileEdit>) -> PatchProposal {
    PatchProposal {
        id: "p1".to_string(),
        title: "Test proposal".to_string(),
        edits,
        selected_tests: vec!["tests/payments_tests.rs".to_string()],
    }
}

#[test]
fn proposal_validation_ranges_and_overlaps() {
    let index = sample_index();
    let good = proposal(vec![FileEdit {
        path: "src/payments.rs".to_string(),
        start_line: 1,
        end_line: 1,
        replacement: vec!["use crate::ledger::post_entry;".to_string()],
        rationale: "narrow the import to what is used".to_string(),
    }]);
    assert!(validate_proposal(&index, &good).is_ok());

    let out_of_range = proposal(vec![FileEdit {
        path: "src/payments.rs".to_string(),
        start_line: 999,
        end_line: 999,
        replacement: vec![],
        rationale: "outside the file entirely".to_string(),
    }]);
    assert!(validate_proposal(&index, &out_of_range).is_err());

    let overlapping = proposal(vec![
        FileEdit {
            path: "src/payments.rs".to_string(),
            start_line: 1,
            end_line: 3,
            replacement: vec![],
            rationale: "first overlapping edit here".to_string(),
        },
        FileEdit {
            path: "src/payments.rs".to_string(),
            start_line: 2,
            end_line: 4,
            replacement: vec![],
            rationale: "second overlapping edit here".to_string(),
        },
    ]);
    assert!(validate_proposal(&index, &overlapping).is_err());
    assert!(validate_proposal(&index, &proposal(vec![])).is_err());
}

#[test]
fn apply_edit_preserves_outside_lines() {
    let lines: Vec<String> = ["a", "b", "c", "d"].iter().map(|s| s.to_string()).collect();
    let replace = FileEdit {
        path: "x.rs".to_string(),
        start_line: 2,
        end_line: 3,
        replacement: vec!["B".to_string()],
        rationale: "replace middle lines".to_string(),
    };
    assert_eq!(apply_edit(&lines, &replace), vec!["a", "B", "d"]);
    let insert = FileEdit {
        path: "x.rs".to_string(),
        start_line: 2,
        end_line: 1,
        replacement: vec!["new".to_string()],
        rationale: "insert before line two".to_string(),
    };
    assert_eq!(apply_edit(&lines, &insert), vec!["a", "new", "b", "c", "d"]);
}

#[test]
fn diff_preview_marks_added_and_removed() {
    let index = sample_index();
    let p = proposal(vec![FileEdit {
        path: "src/payments.rs".to_string(),
        start_line: 1,
        end_line: 1,
        replacement: vec!["use crate::ledger::post_entry;".to_string()],
        rationale: "narrow the import to what is used".to_string(),
    }]);
    let diff = diff_preview(&index, &p);
    assert!(diff.contains("--- a/src/payments.rs"));
    assert!(diff.contains("-use crate::ledger::{post_entry, LedgerEntry};"));
    assert!(diff.contains("+use crate::ledger::post_entry;"));
    assert!(diff.contains("Selected tests: tests/payments_tests.rs"));
}

#[test]
fn review_checklist_covers_gate_and_tests() {
    let index = sample_index();
    let p = proposal(vec![FileEdit {
        path: "src/payments.rs".to_string(),
        start_line: 1,
        end_line: 1,
        replacement: vec!["use crate::ledger::post_entry;".to_string()],
        rationale: "narrow the import to what is used".to_string(),
    }]);
    let items = review_checklist(&index, &p);
    assert!(items.len() >= 5);
    assert!(items.iter().any(|i| i.check == "Approval gate" && i.status == "pass"));
    assert!(items.iter().all(|i| ["pass", "warn", "block"].contains(&i.status.as_str())));
}
