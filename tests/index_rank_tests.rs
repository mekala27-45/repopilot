use repopilot::fixture::sample_index;
use repopilot::index::{index_virtual, is_test_path};
use repopilot::rank::rank_files;
use repopilot::text::tokenize;

#[test]
fn index_extracts_symbols_imports_and_tests() {
    let index = sample_index();
    assert_eq!(index.files.len(), 16);
    let payments = index.file("src/payments.rs").unwrap();
    let names: Vec<&str> = payments.symbols.iter().map(|s| s.name.as_str()).collect();
    assert!(names.contains(&"charge_card"));
    assert!(names.contains(&"refund_payment"));
    assert!(payments.imports.iter().any(|i| i.contains("ledger")));
    assert_eq!(index.test_files().len(), 4);
    assert!(index.file("tests/cart_tests.rs").unwrap().is_test);
    assert!(!index.file("src/cart.rs").unwrap().is_test);
}

#[test]
fn index_virtual_sorts_and_dedupes() {
    let index = index_virtual(&[
        ("src/b.rs", "pub fn beta() {}\n"),
        ("src/a.rs", "pub fn alpha() {}\n"),
        ("src/a.rs", "pub fn alpha() {}\n"),
        ("notes.xyz", "ignored\n"),
    ]);
    let paths: Vec<&str> = index.files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(paths, vec!["src/a.rs", "src/b.rs"]);
}

#[test]
fn test_path_conventions() {
    assert!(is_test_path("tests/auth_tests.rs"));
    assert!(is_test_path("src/cart_test.go"));
    assert!(is_test_path("src/cart.test.ts"));
    assert!(is_test_path("test_cart.py"));
    assert!(!is_test_path("src/cart.rs"));
    assert!(!is_test_path("src/latest.rs"));
}

#[test]
fn tokenize_splits_identifiers_and_drops_stopwords() {
    let tokens = tokenize("The chargeCard and refund_payment failed");
    assert!(tokens.contains(&"charge".to_string()));
    assert!(tokens.contains(&"card".to_string()));
    assert!(tokens.contains(&"refund".to_string()));
    assert!(tokens.contains(&"payment".to_string()));
    assert!(!tokens.contains(&"the".to_string()));
    assert!(!tokens.contains(&"and".to_string()));
}

#[test]
fn ranking_puts_owning_file_first_with_evidence() {
    let index = sample_index();
    let ranked = rank_files(
        &index,
        "refund_payment rejects a partial refund amount",
        5,
    );
    assert_eq!(ranked[0].path, "src/payments.rs");
    assert!(!ranked[0].evidence.is_empty());
    assert!(ranked[0].evidence[0].starts_with("src/payments.rs:"));
}

#[test]
fn ranking_is_deterministic_and_sorted() {
    let index = sample_index();
    let issue = "cart total discount tax pricing";
    let first = rank_files(&index, issue, 8);
    let second = rank_files(&index, issue, 8);
    assert_eq!(first, second);
    assert!(first.windows(2).all(|w| w[0].score >= w[1].score));
    let mut paths: Vec<&str> = first.iter().map(|r| r.path.as_str()).collect();
    paths.sort();
    paths.dedup();
    assert_eq!(paths.len(), first.len());
}

#[test]
fn ranking_empty_issue_returns_nothing() {
    let index = sample_index();
    assert!(rank_files(&index, "the and of", 5).is_empty());
    assert!(rank_files(&index, "", 5).is_empty());
}

#[test]
fn python_and_typescript_symbols_extract() {
    let index = index_virtual(&[
        ("app/service.py", "from app.db import connect\n\ndef handle_request(req):\n    pass\n\nclass Handler:\n    pass\n"),
        ("web/view.ts", "import { render } from './render';\nexport function mountView() {}\nexport interface Props {}\n"),
    ]);
    let py = index.file("app/service.py").unwrap();
    assert!(py.symbols.iter().any(|s| s.name == "handle_request"));
    assert!(py.symbols.iter().any(|s| s.name == "Handler"));
    assert!(py.imports.iter().any(|i| i == "app.db"));
    let ts = index.file("web/view.ts").unwrap();
    assert!(ts.symbols.iter().any(|s| s.name == "mountView"));
    assert!(ts.symbols.iter().any(|s| s.name == "Props"));
}
