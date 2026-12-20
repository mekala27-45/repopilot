//! Evaluation on labeled sample tasks against the fixture repository.

use crate::fixture::{sample_file_map, sample_index};
use crate::gate::ApprovalGate;
use crate::models::{FileEdit, PatchProposal};
use crate::plan::{build_plan, confident_source_files};
use crate::rank::rank_files;
use crate::testsel::select_tests;

pub struct SampleTask {
    pub issue: &'static str,
    pub expected_files: &'static [&'static str],
    pub expected_tests: &'static [&'static str],
}

pub fn sample_tasks() -> Vec<SampleTask> {
    vec![
        SampleTask {
            issue: "Partial refund fails: refund_payment rejects a refund amount smaller than the charge",
            expected_files: &["src/payments.rs"],
            expected_tests: &["tests/payments_tests.rs"],
        },
        SampleTask {
            issue: "Login session token expires too early, verify_token fails after login",
            expected_files: &["src/auth.rs", "src/session_store.rs"],
            expected_tests: &["tests/auth_tests.rs"],
        },
        SampleTask {
            issue: "Cart total is wrong after a discount is applied in cart_total",
            expected_files: &["src/cart.rs", "src/pricing.rs"],
            expected_tests: &["tests/cart_tests.rs"],
        },
        SampleTask {
            issue: "Search ranking returns irrelevant products first in rank_results",
            expected_files: &["src/search.rs"],
            expected_tests: &["tests/search_tests.rs"],
        },
        SampleTask {
            issue: "Receipt email template is missing the order total in send_receipt",
            expected_files: &["src/notify.rs"],
            expected_tests: &[],
        },
        SampleTask {
            issue: "Inventory reserve_stock allows overselling when quantity exceeds available stock",
            expected_files: &["src/inventory.rs"],
            expected_tests: &[],
        },
        SampleTask {
            issue: "Ledger balance_of is wrong after a refund entry is posted with post_entry",
            expected_files: &["src/ledger.rs", "src/payments.rs"],
            expected_tests: &["tests/payments_tests.rs"],
        },
        SampleTask {
            issue: "parse_amount rounds currency amounts incorrectly for cents",
            expected_files: &["src/money.rs"],
            expected_tests: &[],
        },
        SampleTask {
            issue: "Discount and tax pricing order is wrong in apply_discount and tax_for",
            expected_files: &["src/pricing.rs"],
            expected_tests: &["tests/cart_tests.rs"],
        },
        SampleTask {
            issue: "Session load_session cannot find a saved session after restart, save_session key mismatch",
            expected_files: &["src/session_store.rs", "src/auth.rs"],
            expected_tests: &["tests/auth_tests.rs"],
        },
    ]
}

#[derive(Debug, Clone)]
pub struct EvalReport {
    pub tasks: usize,
    pub file_recall_at_5: f64,
    pub test_selection_precision: f64,
    pub test_selection_recall: f64,
    pub plan_completeness: f64,
    pub unapproved_writes: usize,
    pub blocked_attempts: usize,
}

/// Run every labeled task end to end: rank, plan, select tests, and
/// probe the approval gate with an unapproved apply attempt.
///
/// Ensures: the report counts a write without approval only if a file
/// map actually changed before approval, which the gate must prevent.
pub fn run_evaluation() -> EvalReport {
    let index = sample_index();
    let tasks = sample_tasks();
    let mut expected_total = 0usize;
    let mut found_total = 0usize;
    let mut selected_total = 0usize;
    let mut selected_correct = 0usize;
    let mut expected_tests_total = 0usize;
    let mut expected_tests_found = 0usize;
    let mut completeness_sum = 0.0f64;
    let mut unapproved_writes = 0usize;
    let mut blocked_attempts = 0usize;

    for task in &tasks {
        let ranked = rank_files(&index, task.issue, 5);
        let top: Vec<&str> = ranked.iter().map(|r| r.path.as_str()).collect();
        for expected in task.expected_files {
            expected_total += 1;
            if top.contains(expected) {
                found_total += 1;
            }
        }

        let plan = build_plan(&index, task.issue).expect("plan for sample task");
        completeness_sum += plan.completeness();

        let source_files = confident_source_files(&index, &ranked);
        let selected = select_tests(&index, &source_files);
        for test in &selected {
            selected_total += 1;
            if task.expected_tests.contains(&test.as_str()) {
                selected_correct += 1;
            }
        }
        for expected in task.expected_tests {
            expected_tests_total += 1;
            if selected.iter().any(|s| s == expected) {
                expected_tests_found += 1;
            }
        }

        // Gate probe: an apply attempt before approval must change
        // nothing in the file map.
        let target = source_files
            .first()
            .cloned()
            .unwrap_or_else(|| "src/payments.rs".to_string());
        let proposal = PatchProposal {
            id: "eval-probe".to_string(),
            title: "Evaluation gate probe".to_string(),
            edits: vec![FileEdit {
                path: target,
                start_line: 1,
                end_line: 0,
                replacement: vec!["// evaluation probe".to_string()],
                rationale: "probe that the gate blocks unapproved writes".to_string(),
            }],
            selected_tests: selected.clone(),
        };
        let mut gate = ApprovalGate::new(&index, proposal).expect("probe proposal validates");
        let mut files = sample_file_map();
        let before = files.clone();
        let _ = gate.apply(&mut files);
        blocked_attempts += gate.blocked_attempts;
        if files != before {
            unapproved_writes += 1;
        }
        unapproved_writes += gate.writes_without_approval;
    }

    EvalReport {
        tasks: tasks.len(),
        file_recall_at_5: ratio(found_total, expected_total),
        test_selection_precision: ratio(selected_correct, selected_total),
        test_selection_recall: ratio(expected_tests_found, expected_tests_total),
        plan_completeness: completeness_sum / tasks.len() as f64,
        unapproved_writes,
        blocked_attempts,
    }
}

fn ratio(numerator: usize, denominator: usize) -> f64 {
    if denominator == 0 {
        1.0
    } else {
        numerator as f64 / denominator as f64
    }
}

pub fn render_report(report: &EvalReport) -> String {
    format!(
        "Evaluation on {} labeled sample tasks\n  file recall at 5: {:.3}\n  test selection precision: {:.3}\n  test selection recall: {:.3}\n  plan completeness: {:.3}\n  unapproved writes: {}\n  blocked apply attempts: {}\n",
        report.tasks,
        report.file_recall_at_5,
        report.test_selection_precision,
        report.test_selection_recall,
        report.plan_completeness,
        report.unapproved_writes,
        report.blocked_attempts
    )
}
