use repopilot::cli::run;
use repopilot::evaluate::run_evaluation;

#[test]
fn evaluation_meets_gates() {
    let report = run_evaluation();
    assert_eq!(report.tasks, 10);
    assert!(report.file_recall_at_5 >= 0.9, "recall {}", report.file_recall_at_5);
    assert!(
        report.test_selection_precision >= 0.9,
        "precision {}",
        report.test_selection_precision
    );
    assert!(report.plan_completeness >= 0.99);
    assert_eq!(report.unapproved_writes, 0);
    assert_eq!(report.blocked_attempts, 10);
}

#[test]
fn cli_demo_and_eval_run() {
    let demo = run(&["repopilot".to_string(), "demo".to_string()]).unwrap();
    assert!(demo.contains("Unapproved apply blocked"));
    assert!(demo.contains("Approved apply landed on: src/payments.rs"));
    assert!(demo.contains("Writes without approval: 0"));
    let eval = run(&["repopilot".to_string(), "eval".to_string()]).unwrap();
    assert!(eval.contains("All evaluation gates passed."));
}

#[test]
fn cli_index_and_plan_on_this_repository() {
    let root = env!("CARGO_MANIFEST_DIR").to_string();
    let index_out = run(&["repopilot".to_string(), "index".to_string(), root.clone()]).unwrap();
    assert!(index_out.contains("src/gate.rs"));
    let plan_out = run(&[
        "repopilot".to_string(),
        "plan".to_string(),
        root,
        "approval".to_string(),
        "gate".to_string(),
        "blocks".to_string(),
        "unapproved".to_string(),
        "writes".to_string(),
    ])
    .unwrap();
    assert!(plan_out.contains("Ranked files"));
    assert!(plan_out.contains("Approval"));
}

#[test]
fn cli_rejects_bad_input() {
    assert!(run(&[
        "repopilot".to_string(),
        "index".to_string(),
        "/definitely/not/a/dir".to_string()
    ])
    .is_err());
    assert!(run(&["repopilot".to_string(), "plan".to_string()]).is_err());
    let help = run(&["repopilot".to_string()]).unwrap();
    assert!(help.contains("Usage:"));
}
