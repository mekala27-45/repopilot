//! Core records shared across indexing, ranking, planning, and the gate.

use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Symbol {
    pub name: String,
    pub kind: String,
    pub line: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileRecord {
    pub path: String,
    pub language: String,
    pub lines: Vec<String>,
    pub symbols: Vec<Symbol>,
    pub imports: Vec<String>,
    pub is_test: bool,
}

impl FileRecord {
    pub fn content(&self) -> String {
        self.lines.join("\n")
    }

    pub fn module_stem(&self) -> String {
        let base = self.path.rsplit('/').next().unwrap_or(&self.path);
        base.rsplit_once('.')
            .map(|(stem, _)| stem.to_string())
            .unwrap_or_else(|| base.to_string())
    }
}

#[derive(Debug, Clone, Default)]
pub struct RepoIndex {
    pub files: Vec<FileRecord>,
}

impl RepoIndex {
    pub fn file(&self, path: &str) -> Option<&FileRecord> {
        self.files.iter().find(|f| f.path == path)
    }

    pub fn symbol_count(&self) -> usize {
        self.files.iter().map(|f| f.symbols.len()).sum()
    }

    pub fn test_files(&self) -> Vec<&FileRecord> {
        self.files.iter().filter(|f| f.is_test).collect()
    }

    /// Map from symbol name to the path that defines it.
    pub fn symbol_owners(&self) -> BTreeMap<String, String> {
        let mut owners = BTreeMap::new();
        for file in &self.files {
            if file.is_test {
                continue;
            }
            for symbol in &file.symbols {
                owners
                    .entry(symbol.name.clone())
                    .or_insert_with(|| file.path.clone());
            }
        }
        owners
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RankedFile {
    pub path: String,
    pub score: f64,
    pub evidence: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanStep {
    pub title: String,
    pub detail: String,
    pub files: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct IssuePlan {
    pub issue: String,
    pub context: String,
    pub ranked: Vec<RankedFile>,
    pub steps: Vec<PlanStep>,
    pub selected_tests: Vec<String>,
    pub risks: Vec<String>,
}

impl IssuePlan {
    /// Required plan sections, in order.
    pub fn sections(&self) -> Vec<&'static str> {
        let mut present = Vec::new();
        if !self.context.is_empty() {
            present.push("context");
        }
        if !self.ranked.is_empty() {
            present.push("files");
        }
        if !self.steps.is_empty() {
            present.push("steps");
        }
        present.push("tests");
        if !self.risks.is_empty() {
            present.push("risks");
        }
        present.push("approval");
        present
    }

    pub fn completeness(&self) -> f64 {
        self.sections().len() as f64 / 6.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileEdit {
    pub path: String,
    /// 1 based first line replaced, inclusive.
    pub start_line: usize,
    /// 1 based last line replaced, inclusive. Equal to start_line - 1
    /// means a pure insertion before start_line.
    pub end_line: usize,
    pub replacement: Vec<String>,
    pub rationale: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatchProposal {
    pub id: String,
    pub title: String,
    pub edits: Vec<FileEdit>,
    pub selected_tests: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewItem {
    pub check: String,
    pub status: String,
    pub detail: String,
}
