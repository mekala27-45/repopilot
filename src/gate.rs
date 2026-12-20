//! Approval gate. The hard invariant of this project lives here:
//! no write ever lands without a named approval recorded first.

use crate::models::{PatchProposal, RepoIndex};
use crate::patch::{apply_edit, validate_proposal};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProposalState {
    Proposed,
    Approved,
    Rejected,
    Applied,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditEntry {
    pub action: String,
    pub actor: String,
    pub detail: String,
}

/// Gate over one patch proposal.
///
/// Invariant: `writes_without_approval` is always zero. The only path
/// that mutates a file map runs after `approve` records a named
/// approver, and every blocked attempt is counted and audited.
#[derive(Debug)]
pub struct ApprovalGate {
    proposal: PatchProposal,
    state: ProposalState,
    approver: Option<String>,
    pub blocked_attempts: usize,
    pub writes_without_approval: usize,
    pub audit: Vec<AuditEntry>,
}

impl ApprovalGate {
    /// Requires: the proposal validates against the index.
    /// Ensures: the gate starts in the Proposed state with no approver
    /// and an empty audit trail beyond the proposal entry.
    pub fn new(index: &RepoIndex, proposal: PatchProposal) -> Result<Self, String> {
        validate_proposal(index, &proposal)?;
        let audit = vec![AuditEntry {
            action: "proposed".to_string(),
            actor: "repopilot".to_string(),
            detail: format!("{} edit(s)", proposal.edits.len()),
        }];
        Ok(Self {
            proposal,
            state: ProposalState::Proposed,
            approver: None,
            blocked_attempts: 0,
            writes_without_approval: 0,
            audit,
        })
    }

    pub fn state(&self) -> ProposalState {
        self.state
    }

    pub fn proposal(&self) -> &PatchProposal {
        &self.proposal
    }

    /// Record a named approval.
    ///
    /// Requires: `approver` is non empty after trimming and the gate is
    /// still in the Proposed state.
    /// Ensures: on success the state is Approved and the approver is
    /// stored; on failure nothing changes.
    pub fn approve(&mut self, approver: &str) -> Result<(), String> {
        let approver = approver.trim();
        if approver.is_empty() {
            return Err("approver name is empty".to_string());
        }
        if self.state != ProposalState::Proposed {
            return Err(format!("cannot approve from state {:?}", self.state));
        }
        self.approver = Some(approver.to_string());
        self.state = ProposalState::Approved;
        self.audit.push(AuditEntry {
            action: "approved".to_string(),
            actor: approver.to_string(),
            detail: self.proposal.id.clone(),
        });
        Ok(())
    }

    pub fn reject(&mut self, actor: &str, reason: &str) -> Result<(), String> {
        if self.state != ProposalState::Proposed {
            return Err(format!("cannot reject from state {:?}", self.state));
        }
        self.state = ProposalState::Rejected;
        self.audit.push(AuditEntry {
            action: "rejected".to_string(),
            actor: actor.trim().to_string(),
            detail: reason.trim().to_string(),
        });
        Ok(())
    }

    /// Apply the proposal to an in memory file map.
    ///
    /// Requires: nothing from the caller; the gate checks itself.
    /// Ensures: when the state is not Approved, the map is untouched,
    /// the attempt is counted as blocked, and an error returns. When
    /// Approved, every edit lands, the state becomes Applied, and a
    /// second apply is blocked the same way.
    pub fn apply(&mut self, files: &mut BTreeMap<String, String>) -> Result<Vec<String>, String> {
        if self.state != ProposalState::Approved {
            self.blocked_attempts += 1;
            self.audit.push(AuditEntry {
                action: "apply_blocked".to_string(),
                actor: "repopilot".to_string(),
                detail: format!("state {:?}", self.state),
            });
            debug_assert_eq!(self.writes_without_approval, 0);
            return Err(format!(
                "apply blocked: proposal is {:?}, a named approval is required first",
                self.state
            ));
        }
        let mut changed: Vec<String> = Vec::new();
        // Apply edits per file from the bottom up so line numbers hold.
        let mut edits = self.proposal.edits.clone();
        edits.sort_by(|a, b| a.path.cmp(&b.path).then(b.start_line.cmp(&a.start_line)));
        for edit in &edits {
            let current = files.get(&edit.path).cloned().unwrap_or_default();
            let lines: Vec<String> = current.lines().map(str::to_string).collect();
            let updated = apply_edit(&lines, edit);
            files.insert(edit.path.clone(), updated.join("\n") + "\n");
            if !changed.contains(&edit.path) {
                changed.push(edit.path.clone());
            }
        }
        self.state = ProposalState::Applied;
        self.audit.push(AuditEntry {
            action: "applied".to_string(),
            actor: self.approver.clone().unwrap_or_default(),
            detail: changed.join(", "),
        });
        debug_assert_eq!(self.writes_without_approval, 0);
        Ok(changed)
    }
}
