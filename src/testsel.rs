//! Test selection from changed files, symbols, and import edges.

use crate::models::RepoIndex;
use std::collections::BTreeSet;

/// Select test files that exercise the given source files.
///
/// A test is selected when it names a symbol defined in a changed file,
/// imports a changed module, or follows the naming convention for a
/// changed file stem.
///
/// Requires: every path in `changed` may or may not exist in the index;
/// unknown paths are ignored.
/// Ensures: the result is sorted, deduplicated, contains only test
/// files from the index, and never contains a changed source file.
pub fn select_tests(index: &RepoIndex, changed: &[String]) -> Vec<String> {
    let changed_set: BTreeSet<&str> = changed.iter().map(String::as_str).collect();
    let mut watched_symbols: BTreeSet<String> = BTreeSet::new();
    let mut watched_stems: BTreeSet<String> = BTreeSet::new();
    for path in changed {
        if let Some(file) = index.file(path) {
            if file.is_test {
                continue;
            }
            watched_stems.insert(file.module_stem());
            for symbol in &file.symbols {
                watched_symbols.insert(symbol.name.clone());
            }
        }
    }
    let mut selected: BTreeSet<String> = BTreeSet::new();
    for test in index.test_files() {
        if changed_set.contains(test.path.as_str()) {
            selected.insert(test.path.clone());
            continue;
        }
        let content = test.content();
        let names_symbol = watched_symbols
            .iter()
            .any(|name| mentions_identifier(&content, name));
        let imports_module = test.imports.iter().any(|import| {
            watched_stems
                .iter()
                .any(|stem| import.split("::").any(|part| part == stem)
                    || import.rsplit('/').next() == Some(stem.as_str())
                    || import.rsplit('.').next() == Some(stem.as_str()))
        });
        let stem_match = watched_stems.iter().any(|stem| {
            let test_stem = test.module_stem();
            test_stem == format!("{}_test", stem)
                || test_stem == format!("{}_tests", stem)
                || test_stem == format!("test_{}", stem)
        });
        if names_symbol || imports_module || stem_match {
            selected.insert(test.path.clone());
        }
    }
    let result: Vec<String> = selected.into_iter().collect();
    debug_assert!(result.windows(2).all(|w| w[0] < w[1]));
    result
}

/// Whole identifier mention check, so `charge` does not match
/// `charge_card` and `refund_payment` does not match `refund`.
pub fn mentions_identifier(content: &str, name: &str) -> bool {
    if name.is_empty() {
        return false;
    }
    let bytes = content.as_bytes();
    let mut start = 0;
    while let Some(pos) = content[start..].find(name) {
        let at = start + pos;
        let before_ok = at == 0 || {
            let c = bytes[at - 1] as char;
            !c.is_alphanumeric() && c != '_'
        };
        let end = at + name.len();
        let after_ok = end >= bytes.len() || {
            let c = bytes[end] as char;
            !c.is_alphanumeric() && c != '_'
        };
        if before_ok && after_ok {
            return true;
        }
        start = at + 1;
        if start >= content.len() {
            break;
        }
    }
    false
}
