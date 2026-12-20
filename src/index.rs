//! Repository indexing: files, symbols, imports, and test markers.

use crate::models::{FileRecord, RepoIndex, Symbol};
use std::fs;
use std::path::Path;

const SKIP_DIRS: &[&str] = &[".git", "target", "node_modules", "__pycache__", ".venv"];
const MAX_FILE_BYTES: u64 = 512 * 1024;

pub fn language_of(path: &str) -> Option<&'static str> {
    let ext = path.rsplit('.').next()?.to_ascii_lowercase();
    match ext.as_str() {
        "rs" => Some("rust"),
        "py" => Some("python"),
        "ts" | "tsx" => Some("typescript"),
        "js" | "jsx" | "mjs" => Some("javascript"),
        "go" => Some("go"),
        "java" => Some("java"),
        "md" => Some("markdown"),
        "toml" => Some("toml"),
        "txt" => Some("text"),
        _ => None,
    }
}

/// A path counts as a test file by directory or naming convention.
///
/// Ensures: the answer depends only on the path, never on content.
pub fn is_test_path(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    let base = lower.rsplit('/').next().unwrap_or(&lower);
    lower.contains("/tests/")
        || lower.starts_with("tests/")
        || base.contains("_test.")
        || base.contains(".test.")
        || base.starts_with("test_")
        || base.ends_with("_tests.rs")
}

/// Extract symbol definitions from one file.
///
/// Requires: `lines` holds the file content split by line.
/// Ensures: symbols come back in line order with 1 based line numbers,
/// and duplicate names on different lines are kept as separate entries.
pub fn extract_symbols(language: &str, lines: &[String]) -> Vec<Symbol> {
    let mut symbols = Vec::new();
    for (i, raw) in lines.iter().enumerate() {
        let line = raw.trim();
        if let Some((kind, name)) = symbol_on_line(language, line) {
            symbols.push(Symbol {
                name,
                kind: kind.to_string(),
                line: i + 1,
            });
        }
    }
    debug_assert!(symbols.windows(2).all(|w| w[0].line <= w[1].line));
    symbols
}

fn symbol_on_line(language: &str, line: &str) -> Option<(&'static str, String)> {
    let line = line
        .strip_prefix("pub ")
        .or_else(|| line.strip_prefix("pub(crate) "))
        .or_else(|| line.strip_prefix("export "))
        .or_else(|| line.strip_prefix("async "))
        .unwrap_or(line);
    let keywords: &[(&str, &str)] = match language {
        "rust" => &[
            ("fn ", "function"),
            ("struct ", "struct"),
            ("enum ", "enum"),
            ("trait ", "trait"),
            ("impl ", "impl"),
            ("const ", "constant"),
            ("type ", "type"),
        ],
        "python" => &[("def ", "function"), ("class ", "class")],
        "typescript" | "javascript" => &[
            ("function ", "function"),
            ("class ", "class"),
            ("interface ", "interface"),
            ("const ", "constant"),
            ("type ", "type"),
        ],
        "go" => &[("func ", "function"), ("type ", "type")],
        "java" => &[("class ", "class"), ("interface ", "interface")],
        _ => &[],
    };
    for (prefix, kind) in keywords {
        if let Some(rest) = line.strip_prefix(prefix) {
            let rest = rest.trim_start_matches('(');
            // Go methods read `func (r Receiver) Name(`; skip receiver.
            let rest = if language == "go" && line.starts_with("func (") {
                match rest.split_once(')') {
                    Some((_, after)) => after.trim(),
                    None => rest,
                }
            } else {
                rest
            };
            let name: String = rest
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect();
            if name.len() >= 2 && !name.chars().next().unwrap().is_numeric() {
                return Some((kind, name));
            }
        }
    }
    None
}

/// Extract import targets from one file.
///
/// Ensures: every returned entry is a non empty trimmed target string.
pub fn extract_imports(language: &str, lines: &[String]) -> Vec<String> {
    let mut imports = Vec::new();
    for raw in lines {
        let line = raw.trim();
        let target = match language {
            "rust" => line
                .strip_prefix("use ")
                .map(|r| r.trim_end_matches(';').trim().to_string()),
            "python" => line
                .strip_prefix("from ")
                .and_then(|r| r.split_whitespace().next().map(str::to_string))
                .or_else(|| {
                    line.strip_prefix("import ")
                        .and_then(|r| r.split_whitespace().next().map(str::to_string))
                }),
            "typescript" | "javascript" => line
                .split("from ")
                .nth(1)
                .map(|r| r.trim().trim_matches(|c| c == '"' || c == '\'' || c == ';').to_string())
                .or_else(|| {
                    line.strip_prefix("import ")
                        .map(|r| r.trim().trim_matches(|c| c == '"' || c == '\'' || c == ';').to_string())
                }),
            "go" => line
                .strip_prefix("import ")
                .map(|r| r.trim().trim_matches('"').to_string()),
            _ => None,
        };
        if let Some(t) = target {
            if !t.is_empty() {
                imports.push(t);
            }
        }
    }
    imports
}

fn record_for(path: String, content: &str) -> Option<FileRecord> {
    let language = language_of(&path)?;
    let lines: Vec<String> = content.lines().map(str::to_string).collect();
    let symbols = extract_symbols(language, &lines);
    let imports = extract_imports(language, &lines);
    let is_test = is_test_path(&path)
        || lines.iter().any(|l| l.trim() == "#[test]" || l.trim().starts_with("func Test"));
    Some(FileRecord {
        path,
        language: language.to_string(),
        lines,
        symbols,
        imports,
        is_test,
    })
}

/// Build an index from in memory files. Used by the sample fixture and
/// by tests, so evaluation never depends on the host file system.
///
/// Requires: paths use forward slashes and are relative.
/// Ensures: files come back sorted by path, one record per input path
/// with a known language.
pub fn index_virtual(files: &[(&str, &str)]) -> RepoIndex {
    let mut records: Vec<FileRecord> = files
        .iter()
        .filter_map(|(path, content)| record_for(path.to_string(), content))
        .collect();
    records.sort_by(|a, b| a.path.cmp(&b.path));
    records.dedup_by(|a, b| a.path == b.path);
    RepoIndex { files: records }
}

/// Walk a directory and index every readable text file under it.
///
/// Requires: `root` exists and is a directory.
/// Ensures: build output and version control directories are skipped,
/// files over the size cap are skipped, and paths are relative with
/// forward slashes. Unreadable files are skipped, never fatal.
pub fn index_directory(root: &Path) -> Result<RepoIndex, String> {
    if !root.is_dir() {
        return Err(format!("not a directory: {}", root.display()));
    }
    let mut found: Vec<(String, String)> = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let entries = match fs::read_dir(&dir) {
            Ok(e) => e,
            Err(_) => continue,
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            if path.is_dir() {
                if !SKIP_DIRS.contains(&name.as_str()) && !name.starts_with('.') {
                    stack.push(path);
                }
            } else if path.is_file() {
                let rel = path
                    .strip_prefix(root)
                    .unwrap_or(&path)
                    .to_string_lossy()
                    .replace('\\', "/");
                if language_of(&rel).is_none() {
                    continue;
                }
                if entry.metadata().map(|m| m.len()).unwrap_or(0) > MAX_FILE_BYTES {
                    continue;
                }
                if let Ok(content) = fs::read_to_string(&path) {
                    found.push((rel, content));
                }
            }
        }
    }
    found.sort();
    let refs: Vec<(&str, &str)> = found
        .iter()
        .map(|(p, c)| (p.as_str(), c.as_str()))
        .collect();
    Ok(index_virtual(&refs))
}
