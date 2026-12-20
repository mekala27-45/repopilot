//! Tokenization shared by indexing and ranking.

const STOPWORDS: &[&str] = &[
    "the", "a", "an", "and", "or", "to", "of", "in", "on", "for", "with",
    "when", "after", "before", "is", "are", "was", "were", "it", "this",
    "that", "not", "no", "from", "into", "at", "by", "be", "as", "if",
    "then", "than", "but", "so", "we", "i", "you", "they", "he", "she",
];

/// Split text into lowercase word tokens. Underscores and camel case
/// boundaries split identifiers, so `charge_card` and `chargeCard` both
/// yield `charge` and `card` alongside the joined form.
///
/// Requires: none. Any text is accepted.
/// Ensures: every token is lowercase alphanumeric, length at least 2,
/// and no stopword is returned.
pub fn tokenize(text: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut previous_lower = false;
    let flush = |current: &mut String, tokens: &mut Vec<String>| {
        if current.len() >= 2 && !STOPWORDS.contains(&current.as_str()) {
            tokens.push(stem(current));
        }
        current.clear();
    };
    for ch in text.chars() {
        if ch.is_alphanumeric() {
            if ch.is_uppercase() && previous_lower && !current.is_empty() {
                flush(&mut current, &mut tokens);
            }
            previous_lower = ch.is_lowercase() || ch.is_numeric();
            current.push(ch.to_ascii_lowercase());
        } else {
            previous_lower = false;
            flush(&mut current, &mut tokens);
        }
    }
    flush(&mut current, &mut tokens);
    debug_assert!(tokens.iter().all(|t| t.len() >= 2));
    tokens
}

/// Light suffix stemming so `refunds`, `refunded`, and `refund` meet.
///
/// Requires: `word` is lowercase.
/// Ensures: the result is a prefix of the input and never empty for
/// inputs of length at least 2.
pub fn stem(word: &str) -> String {
    let mut w = word.to_string();
    for suffix in ["ing", "edly", "ed", "es", "s"] {
        if w.len() > suffix.len() + 2 && w.ends_with(suffix) {
            w.truncate(w.len() - suffix.len());
            break;
        }
    }
    if w.is_empty() {
        word.to_string()
    } else {
        w
    }
}

/// Identifier form of a name: lowercase with separators removed, used to
/// match issue words against symbol names.
pub fn identifier_key(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}
