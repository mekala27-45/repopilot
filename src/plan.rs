//! Issue to plan mapping with evidence, steps, tests, and risks.

use crate::models::{IssuePlan, PlanStep, RankedFile, RepoIndex};
use crate::rank::rank_files;
use crate::testsel::select_tests;

/// Build a work plan for an issue against an index.
///
/// Requires: `issue` is non empty after trimming.
/// Ensures: the plan carries ranked files with evidence, ordered steps,
/// selected tests for the top source files, and named risks. The plan
/// is advice only; building it writes nothing anywhere.
pub fn build_plan(index: &RepoIndex, issue: &str) -> Result<IssuePlan, String> {
    let issue = issue.trim();
    if issue.is_empty() {
        return Err("issue text is empty".to_string());
    }
    let ranked = rank_files(index, issue, 8);
    if ranked.is_empty() {
        return Err("no file in the index matches the issue terms".to_string());
    }
    let source_files = confident_source_files(index, &ranked);
    let selected_tests = select_tests(index, &source_files);

    let top = &ranked[0];
    let context = format!(
        "Issue maps most strongly to {} (score {:.2}). {} file(s) ranked with evidence, {} test file(s) selected.",
        top.path,
        top.score,
        ranked.len(),
        selected_tests.len()
    );

    let mut steps = Vec::new();
    steps.push(PlanStep {
        title: "Reproduce".to_string(),
        detail: format!(
            "Write or locate a failing case for the issue before changing code. Start from the evidence in {}.",
            top.path
        ),
        files: source_files.clone(),
    });
    steps.push(PlanStep {
        title: "Locate".to_string(),
        detail: "Read the ranked files in order and confirm the symbols named in the evidence own the behavior."
            .to_string(),
        files: ranked.iter().take(5).map(|r| r.path.clone()).collect(),
    });
    steps.push(PlanStep {
        title: "Change".to_string(),
        detail: "Prepare a patch proposal with the smallest edit that fixes the reproduced case. No file changes until a named approver approves the proposal."
            .to_string(),
        files: source_files.clone(),
    });
    steps.push(PlanStep {
        title: "Verify".to_string(),
        detail: if selected_tests.is_empty() {
            "No existing test covers the ranked files. Add a regression test, then run the full suite."
                .to_string()
        } else {
            format!(
                "Run the selected tests first ({}), then the full suite.",
                selected_tests.join(", ")
            )
        },
        files: selected_tests.clone(),
    });
    steps.push(PlanStep {
        title: "Review".to_string(),
        detail: "Walk the review checklist on the proposal diff before approval.".to_string(),
        files: source_files.clone(),
    });

    let mut risks = Vec::new();
    if selected_tests.is_empty() {
        risks.push("No test coverage found for the ranked source files.".to_string());
    }
    if ranked.len() >= 2 && ranked[1].score > ranked[0].score * 0.85 {
        risks.push(format!(
            "Ranking is close between {} and {}; confirm ownership before editing.",
            ranked[0].path, ranked[1].path
        ));
    }
    let public_symbols: usize = source_files
        .iter()
        .filter_map(|p| index.file(p))
        .flat_map(|f| f.symbols.iter())
        .count();
    if public_symbols >= 6 {
        risks.push(format!(
            "Ranked files define {} symbols; check callers before changing signatures.",
            public_symbols
        ));
    }
    if risks.is_empty() {
        risks.push("No structural risk flagged; keep the edit small and covered.".to_string());
    }

    Ok(IssuePlan {
        issue: issue.to_string(),
        context,
        ranked,
        steps,
        selected_tests,
        risks,
    })
}

pub fn render_plan(plan: &IssuePlan) -> String {
    let mut out = String::new();
    out.push_str(&format!("Issue: {}\n\n", plan.issue));
    out.push_str(&format!("Context\n  {}\n\n", plan.context));
    out.push_str("Ranked files\n");
    for ranked in &plan.ranked {
        out.push_str(&format!("  {:.2}  {}\n", ranked.score, ranked.path));
        for line in &ranked.evidence {
            out.push_str(&format!("        {}\n", line));
        }
    }
    out.push_str("\nSteps\n");
    for (i, step) in plan.steps.iter().enumerate() {
        out.push_str(&format!("  {}. {}: {}\n", i + 1, step.title, step.detail));
    }
    out.push_str("\nSelected tests\n");
    if plan.selected_tests.is_empty() {
        out.push_str("  none selected\n");
    } else {
        for test in &plan.selected_tests {
            out.push_str(&format!("  {}\n", test));
        }
    }
    out.push_str("\nRisks\n");
    for risk in &plan.risks {
        out.push_str(&format!("  - {}\n", risk));
    }
    out.push_str("\nApproval\n  No writes happen without a named approver on the patch proposal.\n");
    out
}

/// Source files confident enough to drive test selection: non test
/// files scoring at least 55 percent of the top ranked file, at most
/// three. Weak matches stay in the ranked list as context but do not
/// pull their tests into the plan.
///
/// Ensures: the top ranked source file is always included when one
/// exists, and the result preserves ranking order.
pub fn confident_source_files(index: &RepoIndex, ranked: &[RankedFile]) -> Vec<String> {
    let Some(top) = ranked.first() else {
        return Vec::new();
    };
    let cutoff = top.score * 0.55;
    ranked
        .iter()
        .filter(|r| r.score >= cutoff)
        .filter(|r| index.file(&r.path).map(|f| !f.is_test).unwrap_or(false))
        .take(3)
        .map(|r| r.path.clone())
        .collect()
}
