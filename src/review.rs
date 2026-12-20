//! Review checklist for a patch proposal.

use crate::models::{PatchProposal, RepoIndex, ReviewItem};
use crate::patch::validate_proposal;
use crate::testsel::select_tests;

/// Build the review checklist a human walks before approving.
///
/// Ensures: the checklist always covers scope, tests, public surface,
/// and the approval requirement, with a status of pass, warn, or block
/// on every item.
pub fn review_checklist(index: &RepoIndex, proposal: &PatchProposal) -> Vec<ReviewItem> {
    let mut items = Vec::new();
    let valid = validate_proposal(index, proposal);
    items.push(ReviewItem {
        check: "Proposal validates against the index".to_string(),
        status: if valid.is_ok() { "pass" } else { "block" }.to_string(),
        detail: valid.err().unwrap_or_else(|| "all edits in range, no overlaps".to_string()),
    });

    let touched: Vec<String> = {
        let mut paths: Vec<String> = proposal.edits.iter().map(|e| e.path.clone()).collect();
        paths.sort();
        paths.dedup();
        paths
    };
    items.push(ReviewItem {
        check: "Scope stays small".to_string(),
        status: if touched.len() <= 3 { "pass" } else { "warn" }.to_string(),
        detail: format!("{} file(s) touched: {}", touched.len(), touched.join(", ")),
    });

    let expected_tests = select_tests(index, &touched);
    let missing: Vec<&String> = expected_tests
        .iter()
        .filter(|t| !proposal.selected_tests.contains(t))
        .collect();
    items.push(ReviewItem {
        check: "Selected tests cover the touched files".to_string(),
        status: if missing.is_empty() { "pass" } else { "warn" }.to_string(),
        detail: if expected_tests.is_empty() {
            "no existing test exercises the touched files; add a regression test".to_string()
        } else if missing.is_empty() {
            format!("{} test file(s) selected", proposal.selected_tests.len())
        } else {
            format!(
                "not selected: {}",
                missing.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")
            )
        },
    });

    let edited_symbols: Vec<String> = proposal
        .edits
        .iter()
        .filter_map(|edit| index.file(&edit.path).map(|file| (edit, file)))
        .flat_map(|(edit, file)| {
            file.symbols
                .iter()
                .filter(move |s| edit.end_line >= edit.start_line && s.line >= edit.start_line && s.line <= edit.end_line)
                .map(|s| format!("{} in {}", s.name, file.path))
        })
        .collect();
    items.push(ReviewItem {
        check: "Symbol definitions inside edited ranges".to_string(),
        status: if edited_symbols.is_empty() { "pass" } else { "warn" }.to_string(),
        detail: if edited_symbols.is_empty() {
            "no definition line is edited".to_string()
        } else {
            format!("check callers of {}", edited_symbols.join(", "))
        },
    });

    let rationale_ok = proposal
        .edits
        .iter()
        .all(|e| e.rationale.trim().len() >= 10);
    items.push(ReviewItem {
        check: "Every edit carries a rationale".to_string(),
        status: if rationale_ok { "pass" } else { "warn" }.to_string(),
        detail: if rationale_ok {
            "rationales present".to_string()
        } else {
            "at least one rationale is missing or too short".to_string()
        },
    });

    items.push(ReviewItem {
        check: "Approval gate".to_string(),
        status: "pass".to_string(),
        detail: "no write lands until a named approver approves this proposal".to_string(),
    });
    items
}

pub fn render_checklist(items: &[ReviewItem]) -> String {
    let mut out = String::from("Review checklist\n");
    for item in items {
        out.push_str(&format!("  [{}] {}: {}\n", item.status, item.check, item.detail));
    }
    out
}
