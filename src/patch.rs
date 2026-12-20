//! Patch proposal format, path validation, and diff preview.

use crate::models::{FileEdit, PatchProposal, RepoIndex};

/// Validate that an edit path stays inside the repository.
///
/// Requires: none.
/// Ensures: accepted paths are relative, use forward slashes, contain
/// no parent or current directory segments, and are never empty.
pub fn validate_path(path: &str) -> Result<(), String> {
    if path.is_empty() {
        return Err("edit path is empty".to_string());
    }
    if path.starts_with('/') || path.contains('\\') || path.contains(':') {
        return Err(format!("edit path must be relative with forward slashes: {}", path));
    }
    for segment in path.split('/') {
        if segment.is_empty() || segment == "." || segment == ".." {
            return Err(format!("edit path has an unsafe segment: {}", path));
        }
    }
    Ok(())
}

/// Validate a whole proposal against the index.
///
/// Ensures: every edit targets an indexed file, line ranges fall inside
/// that file, edits to one file do not overlap, and the proposal holds
/// at least one edit. A valid proposal still writes nothing; the gate
/// decides when writes may happen.
pub fn validate_proposal(index: &RepoIndex, proposal: &PatchProposal) -> Result<(), String> {
    if proposal.edits.is_empty() {
        return Err("proposal has no edits".to_string());
    }
    let mut ranges: Vec<(&str, usize, usize)> = Vec::new();
    for edit in &proposal.edits {
        validate_path(&edit.path)?;
        let file = index
            .file(&edit.path)
            .ok_or_else(|| format!("edit targets a file outside the index: {}", edit.path))?;
        if edit.start_line == 0 || edit.start_line > file.lines.len() + 1 {
            return Err(format!(
                "edit start line {} is outside {} ({} lines)",
                edit.start_line,
                edit.path,
                file.lines.len()
            ));
        }
        if edit.end_line >= edit.start_line && edit.end_line > file.lines.len() {
            return Err(format!(
                "edit end line {} is outside {} ({} lines)",
                edit.end_line,
                edit.path,
                file.lines.len()
            ));
        }
        if edit.end_line + 1 < edit.start_line {
            return Err(format!("edit range is inverted for {}", edit.path));
        }
        for (path, start, end) in &ranges {
            if *path == edit.path && edit.start_line <= *end && *start <= edit.end_line.max(edit.start_line) {
                return Err(format!("overlapping edits for {}", edit.path));
            }
        }
        ranges.push((&edit.path, edit.start_line, edit.end_line.max(edit.start_line)));
    }
    Ok(())
}

/// Apply one edit to file lines, returning new lines.
///
/// Requires: the edit range is valid for `lines` (see validate_proposal).
/// Ensures: lines outside the range are preserved in order, and the
/// input slice is not modified.
pub fn apply_edit(lines: &[String], edit: &FileEdit) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let start = edit.start_line - 1;
    out.extend_from_slice(&lines[..start.min(lines.len())]);
    out.extend(edit.replacement.iter().cloned());
    let after = if edit.end_line >= edit.start_line {
        edit.end_line
    } else {
        start
    };
    if after < lines.len() {
        out.extend_from_slice(&lines[after..]);
    }
    out
}

/// Render a unified diff style preview with three context lines.
///
/// Ensures: the preview names every edited file, marks removed lines
/// with `-` and added lines with `+`, and changes nothing on disk.
pub fn diff_preview(index: &RepoIndex, proposal: &PatchProposal) -> String {
    let mut out = String::new();
    out.push_str(&format!("Proposal {}: {}\n", proposal.id, proposal.title));
    for edit in &proposal.edits {
        out.push_str(&format!("\n--- a/{}\n+++ b/{}\n", edit.path, edit.path));
        out.push_str(&format!("Rationale: {}\n", edit.rationale));
        let Some(file) = index.file(&edit.path) else {
            out.push_str("(file not in index)\n");
            continue;
        };
        let context_before = edit.start_line.saturating_sub(4);
        for line in &file.lines[context_before..(edit.start_line - 1).min(file.lines.len())] {
            out.push_str(&format!(" {}\n", line));
        }
        if edit.end_line >= edit.start_line {
            for line in &file.lines[(edit.start_line - 1)..edit.end_line.min(file.lines.len())] {
                out.push_str(&format!("-{}\n", line));
            }
        }
        for line in &edit.replacement {
            out.push_str(&format!("+{}\n", line));
        }
        let after = if edit.end_line >= edit.start_line {
            edit.end_line
        } else {
            edit.start_line - 1
        };
        for line in file.lines.iter().skip(after).take(3) {
            out.push_str(&format!(" {}\n", line));
        }
    }
    if !proposal.selected_tests.is_empty() {
        out.push_str(&format!(
            "\nSelected tests: {}\n",
            proposal.selected_tests.join(", ")
        ));
    }
    out
}
