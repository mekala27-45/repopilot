//! Evidence based relevance ranking of files for an issue.

use crate::models::{RankedFile, RepoIndex};
use crate::text::{identifier_key, tokenize};
use std::collections::{BTreeMap, HashMap};

/// Rank files for an issue with term frequency inverse document
/// frequency scoring, symbol name boosts, and path boosts. Every
/// returned file carries evidence lines that mention issue terms.
///
/// Requires: `limit` is at least 1.
/// Ensures: results are sorted by score descending with path ascending
/// as the tie break, every score is positive, no path repeats, and the
/// same index and issue always produce the same ranking.
pub fn rank_files(index: &RepoIndex, issue: &str, limit: usize) -> Vec<RankedFile> {
    assert!(limit >= 1, "limit must be at least 1");
    let issue_tokens = tokenize(issue);
    if issue_tokens.is_empty() || index.files.is_empty() {
        return Vec::new();
    }
    // A stable summation order keeps floating-point scores reproducible.
    let mut issue_terms: BTreeMap<String, usize> = BTreeMap::new();
    for token in &issue_tokens {
        *issue_terms.entry(token.clone()).or_insert(0) += 1;
    }
    let issue_keys: Vec<String> = issue
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .filter(|w| w.len() >= 3)
        .map(identifier_key)
        .collect();

    let total = index.files.len() as f64;
    let mut doc_freq: HashMap<String, usize> = HashMap::new();
    let mut file_tokens: Vec<HashMap<String, usize>> = Vec::new();
    for file in &index.files {
        let mut counts: HashMap<String, usize> = HashMap::new();
        for token in tokenize(&file.content()) {
            *counts.entry(token).or_insert(0) += 1;
        }
        for term in counts.keys() {
            *doc_freq.entry(term.clone()).or_insert(0) += 1;
        }
        file_tokens.push(counts);
    }

    let mut ranked: Vec<RankedFile> = Vec::new();
    for (i, file) in index.files.iter().enumerate() {
        let mut score = 0.0f64;
        let counts = &file_tokens[i];
        let doc_len: usize = counts.values().sum();
        let norm = (doc_len as f64).sqrt().max(1.0);
        for (term, issue_count) in &issue_terms {
            if let Some(&tf) = counts.get(term) {
                let df = *doc_freq.get(term).unwrap_or(&1) as f64;
                let idf = ((total + 1.0) / (df + 1.0)).ln() + 1.0;
                score += (*issue_count as f64) * (1.0 + (tf as f64).ln()) * idf / norm * 10.0;
            }
        }
        // Symbol name match is the strongest single signal.
        for symbol in &file.symbols {
            let key = identifier_key(&symbol.name);
            let symbol_tokens = tokenize(&symbol.name);
            if issue_keys.iter().any(|k| *k == key) {
                score += 6.0;
            } else {
                let hits = symbol_tokens
                    .iter()
                    .filter(|t| issue_terms.contains_key(*t))
                    .count();
                if hits > 0 && hits == symbol_tokens.len() {
                    score += 3.0;
                } else if hits > 0 {
                    score += 1.0;
                }
            }
        }
        // Path tokens matching the issue add a smaller boost.
        for token in tokenize(&file.path) {
            if issue_terms.contains_key(&token) {
                score += 1.5;
            }
        }
        if file.is_test {
            score *= 0.55;
        }
        if score <= 0.0 {
            continue;
        }
        ranked.push(RankedFile {
            path: file.path.clone(),
            score,
            evidence: evidence_lines(file, &issue_terms),
        });
    }
    ranked.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.path.cmp(&b.path))
    });
    ranked.truncate(limit);
    debug_assert!(ranked.windows(2).all(|w| w[0].score >= w[1].score));
    debug_assert!(ranked.iter().all(|r| r.score > 0.0));
    ranked
}

fn evidence_lines(
    file: &crate::models::FileRecord,
    issue_terms: &BTreeMap<String, usize>,
) -> Vec<String> {
    let mut scored: Vec<(usize, usize, String)> = Vec::new();
    for (i, line) in file.lines.iter().enumerate() {
        let tokens = tokenize(line);
        let hits = tokens.iter().filter(|t| issue_terms.contains_key(*t)).count();
        if hits > 0 {
            scored.push((hits, i + 1, line.trim().to_string()));
        }
    }
    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    scored
        .into_iter()
        .take(3)
        .map(|(_, line_no, text)| format!("{}:{}: {}", file.path, line_no, text))
        .collect()
}
