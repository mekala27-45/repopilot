use repopilot::fixture::{sample_file_map, sample_index};
use repopilot::gate::{ApprovalGate, ProposalState};
use repopilot::models::{FileEdit, PatchProposal};

fn probe_proposal() -> PatchProposal {
    PatchProposal {
        id: "probe".to_string(),
        title: "Probe proposal".to_string(),
        edits: vec![FileEdit {
            path: "src/payments.rs".to_string(),
            start_line: 1,
            end_line: 0,
            replacement: vec!["// probe line".to_string()],
            rationale: "probe the approval gate behavior".to_string(),
        }],
        selected_tests: vec!["tests/payments_tests.rs".to_string()],
    }
}

#[test]
fn unapproved_apply_changes_nothing() {
    let index = sample_index();
    let mut gate = ApprovalGate::new(&index, probe_proposal()).unwrap();
    let mut files = sample_file_map();
    let before = files.clone();
    assert!(gate.apply(&mut files).is_err());
    assert_eq!(files, before);
    assert_eq!(gate.blocked_attempts, 1);
    assert_eq!(gate.writes_without_approval, 0);
    assert_eq!(gate.state(), ProposalState::Proposed);
}

#[test]
fn approved_apply_lands_once_then_blocks() {
    let index = sample_index();
    let mut gate = ApprovalGate::new(&index, probe_proposal()).unwrap();
    let mut files = sample_file_map();
    gate.approve("Ajay Mekala").unwrap();
    let changed = gate.apply(&mut files).unwrap();
    assert_eq!(changed, vec!["src/payments.rs".to_string()]);
    assert!(files["src/payments.rs"].starts_with("// probe line\n"));
    assert_eq!(gate.state(), ProposalState::Applied);
    let after = files.clone();
    assert!(gate.apply(&mut files).is_err());
    assert_eq!(files, after);
    assert_eq!(gate.writes_without_approval, 0);
}

#[test]
fn empty_approver_and_reject_block_writes() {
    let index = sample_index();
    let mut gate = ApprovalGate::new(&index, probe_proposal()).unwrap();
    assert!(gate.approve("   ").is_err());
    gate.reject("Ajay Mekala", "not now").unwrap();
    let mut files = sample_file_map();
    let before = files.clone();
    assert!(gate.apply(&mut files).is_err());
    assert_eq!(files, before);
    assert!(gate.approve("Ajay Mekala").is_err());
}

/// Property style check: for many pseudo random action sequences, the
/// file map only ever changes after a named approval, and the
/// writes without approval counter stays at zero.
#[test]
fn gate_invariant_holds_across_action_sequences() {
    let index = sample_index();
    let mut seed: u64 = 0x9e3779b97f4a7c15;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    for _round in 0..200 {
        let mut gate = ApprovalGate::new(&index, probe_proposal()).unwrap();
        let mut files = sample_file_map();
        let original = files.clone();
        let mut approved = false;
        for _step in 0..12 {
            match next() % 4 {
                0 => {
                    let _ = gate.apply(&mut files);
                }
                1 => {
                    if gate.approve("Ajay Mekala").is_ok() {
                        approved = true;
                    }
                }
                2 => {
                    let _ = gate.reject("Ajay Mekala", "hold");
                }
                _ => {
                    let _ = gate.approve("");
                }
            }
            if !approved {
                assert_eq!(files, original, "write landed before approval");
            }
            assert_eq!(gate.writes_without_approval, 0);
        }
    }
}

/// Property style check: ranking never repeats a path and scores stay
/// positive and sorted for varied issue text.
#[test]
fn ranking_invariants_hold_for_varied_issues() {
    use repopilot::rank::rank_files;
    let index = sample_index();
    let issues = [
        "refund payment amount",
        "session token login expiry",
        "cart discount tax total",
        "search products ranking",
        "stock reserve inventory quantity",
        "receipt template email total",
        "ledger balance entry account",
        "money parse cents rounding",
    ];
    for issue in issues {
        let ranked = rank_files(&index, issue, 8);
        assert!(!ranked.is_empty(), "no ranking for {}", issue);
        assert!(ranked.iter().all(|r| r.score > 0.0));
        assert!(ranked.windows(2).all(|w| w[0].score >= w[1].score));
        let mut paths: Vec<&str> = ranked.iter().map(|r| r.path.as_str()).collect();
        let count = paths.len();
        paths.sort();
        paths.dedup();
        assert_eq!(paths.len(), count);
    }
}
