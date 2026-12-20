//! Command line interface: index, plan, demo, and eval.

use crate::evaluate::{render_report, run_evaluation};
use crate::fixture::{sample_file_map, sample_index};
use crate::gate::ApprovalGate;
use crate::index::index_directory;
use crate::models::{FileEdit, PatchProposal, RepoIndex};
use crate::patch::diff_preview;
use crate::plan::{build_plan, render_plan};
use crate::review::{render_checklist, review_checklist};
use std::path::Path;

pub fn run(args: &[String]) -> Result<String, String> {
    let command = args.get(1).map(String::as_str).unwrap_or("help");
    match command {
        "index" => {
            let dir = args.get(2).ok_or("usage: repopilot index <directory>")?;
            let index = index_directory(Path::new(dir))?;
            Ok(render_index(&index))
        }
        "plan" => {
            let dir = args.get(2).ok_or("usage: repopilot plan <directory> <issue words>")?;
            let issue = args[3..].join(" ");
            if issue.trim().is_empty() {
                return Err("usage: repopilot plan <directory> <issue words>".to_string());
            }
            let index = index_directory(Path::new(dir))?;
            let plan = build_plan(&index, &issue)?;
            Ok(render_plan(&plan))
        }
        "demo" => Ok(demo()),
        "eval" => {
            let report = run_evaluation();
            let mut out = render_report(&report);
            let gates_ok = report.file_recall_at_5 >= 0.9
                && report.test_selection_precision >= 0.9
                && report.plan_completeness >= 0.99
                && report.unapproved_writes == 0;
            out.push_str(if gates_ok {
                "All evaluation gates passed.\n"
            } else {
                "Evaluation gates FAILED.\n"
            });
            if gates_ok {
                Ok(out)
            } else {
                Err(out)
            }
        }
        _ => Ok(help()),
    }
}

fn help() -> String {
    "repopilot: coding assistant for a sample repository\n\nUsage:\n  repopilot index <directory>            Index files, symbols, imports, tests\n  repopilot plan <directory> <issue>     Rank files and build a work plan\n  repopilot demo                         Run the sample repository end to end\n  repopilot eval                         Run labeled sample task evaluation\n".to_string()
}

fn render_index(index: &RepoIndex) -> String {
    let mut out = format!(
        "Indexed {} file(s), {} symbol(s), {} test file(s)\n",
        index.files.len(),
        index.symbol_count(),
        index.test_files().len()
    );
    for file in &index.files {
        out.push_str(&format!(
            "  {} [{}]{} symbols: {}\n",
            file.path,
            file.language,
            if file.is_test { " test" } else { "" },
            file.symbols
                .iter()
                .map(|s| s.name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    out
}

/// End to end run on the sample repository: index, plan, proposal,
/// review checklist, blocked unapproved apply, approved apply.
pub fn demo() -> String {
    let index = sample_index();
    let mut out = String::new();
    out.push_str("Sample repository\n");
    out.push_str(&render_index(&index));
    out.push('\n');

    let issue = "Partial refund fails: refund_payment rejects a refund amount smaller than the charge";
    let plan = build_plan(&index, issue).expect("demo plan");
    out.push_str(&render_plan(&plan));
    out.push('\n');

    let payments = index.file("src/payments.rs").expect("fixture payments");
    let refund_line = payments
        .symbols
        .iter()
        .find(|s| s.name == "refund_payment")
        .map(|s| s.line)
        .unwrap_or(1);
    let proposal = PatchProposal {
        id: "demo-1".to_string(),
        title: "Guard partial refunds against over refund".to_string(),
        edits: vec![FileEdit {
            path: "src/payments.rs".to_string(),
            start_line: refund_line,
            end_line: refund_line - 1,
            replacement: vec![
                "// Partial refunds post a negative entry capped at the charged amount.".to_string(),
            ],
            rationale: "document the partial refund cap at the definition site".to_string(),
        }],
        selected_tests: plan.selected_tests.clone(),
    };
    out.push_str(&diff_preview(&index, &proposal));
    out.push('\n');
    out.push_str(&render_checklist(&review_checklist(&index, &proposal)));
    out.push('\n');

    let mut gate = ApprovalGate::new(&index, proposal).expect("demo proposal validates");
    let mut files = sample_file_map();
    let before = files.clone();
    match gate.apply(&mut files) {
        Ok(_) => out.push_str("ERROR: unapproved apply went through\n"),
        Err(message) => out.push_str(&format!("Unapproved apply blocked: {}\n", message)),
    }
    out.push_str(&format!(
        "File map unchanged after blocked apply: {}\n",
        files == before
    ));
    gate.approve("Ajay Mekala").expect("named approval");
    match gate.apply(&mut files) {
        Ok(changed) => out.push_str(&format!(
            "Approved apply landed on: {}\n",
            changed.join(", ")
        )),
        Err(message) => out.push_str(&format!("Approved apply failed: {}\n", message)),
    }
    out.push_str(&format!(
        "Blocked attempts: {}. Writes without approval: {}.\n",
        gate.blocked_attempts, gate.writes_without_approval
    ));
    out.push_str("Audit trail\n");
    for entry in &gate.audit {
        out.push_str(&format!("  {} by {}: {}\n", entry.action, entry.actor, entry.detail));
    }
    out
}
