//! Sample repository fixture: a small store backend used by the demo
//! and by evaluation, so both run the same code paths as a real index.

use crate::models::RepoIndex;
use crate::index::index_virtual;
use std::collections::BTreeMap;

pub fn sample_files() -> Vec<(&'static str, &'static str)> {
    vec![
        (
            "src/money.rs",
            "pub struct Money {\n    pub cents: i64,\n}\n\npub fn parse_amount(text: &str) -> Result<Money, String> {\n    // Parse a decimal amount into cents with rounding half up.\n    let cleaned = text.trim().trim_start_matches('$');\n    let value: f64 = cleaned.parse().map_err(|_| \"bad amount\".to_string())?;\n    Ok(Money { cents: (value * 100.0).round() as i64 })\n}\n\npub fn format_amount(money: &Money) -> String {\n    format!(\"${}.{:02}\", money.cents / 100, (money.cents % 100).abs())\n}\n",
        ),
        (
            "src/ledger.rs",
            "use crate::money::Money;\n\npub struct LedgerEntry {\n    pub account: String,\n    pub amount: Money,\n}\n\npub fn post_entry(entries: &mut Vec<LedgerEntry>, account: &str, amount: Money) {\n    entries.push(LedgerEntry { account: account.to_string(), amount });\n}\n\npub fn balance_of(entries: &[LedgerEntry], account: &str) -> i64 {\n    entries.iter().filter(|e| e.account == account).map(|e| e.amount.cents).sum()\n}\n",
        ),
        (
            "src/payments.rs",
            "use crate::ledger::{post_entry, LedgerEntry};\nuse crate::money::Money;\n\npub enum PaymentError {\n    Declined,\n    AmountTooLarge,\n}\n\npub fn charge_card(entries: &mut Vec<LedgerEntry>, amount: Money) -> Result<String, PaymentError> {\n    if amount.cents <= 0 {\n        return Err(PaymentError::Declined);\n    }\n    post_entry(entries, \"sales\", Money { cents: amount.cents });\n    Ok(\"charged\".to_string())\n}\n\npub fn refund_payment(entries: &mut Vec<LedgerEntry>, amount: Money) -> Result<String, PaymentError> {\n    // Partial refund: post a negative entry for the refund amount.\n    if amount.cents <= 0 {\n        return Err(PaymentError::Declined);\n    }\n    post_entry(entries, \"sales\", Money { cents: -amount.cents });\n    Ok(\"refunded\".to_string())\n}\n",
        ),
        (
            "src/auth.rs",
            "pub struct Session {\n    pub user: String,\n    pub token: String,\n    pub expires_at: u64,\n}\n\npub fn login(user: &str, password_ok: bool, now: u64) -> Option<Session> {\n    if !password_ok {\n        return None;\n    }\n    Some(Session { user: user.to_string(), token: format!(\"tok-{}\", user), expires_at: now + 3600 })\n}\n\npub fn verify_token(session: &Session, token: &str, now: u64) -> bool {\n    session.token == token && now < session.expires_at\n}\n",
        ),
        (
            "src/session_store.rs",
            "use crate::auth::Session;\nuse std::collections::HashMap;\n\npub fn save_session(store: &mut HashMap<String, Session>, session: Session) {\n    store.insert(session.token.clone(), session);\n}\n\npub fn load_session(store: &HashMap<String, Session>, token: &str) -> Option<&Session> {\n    store.get(token)\n}\n",
        ),
        (
            "src/pricing.rs",
            "pub fn apply_discount(total_cents: i64, percent: i64) -> i64 {\n    total_cents - total_cents * percent / 100\n}\n\npub fn tax_for(total_cents: i64, rate_percent: i64) -> i64 {\n    total_cents * rate_percent / 100\n}\n",
        ),
        (
            "src/cart.rs",
            "use crate::pricing::{apply_discount, tax_for};\n\npub struct Cart {\n    pub items: Vec<(String, i64)>,\n}\n\npub fn add_item(cart: &mut Cart, name: &str, price_cents: i64) {\n    cart.items.push((name.to_string(), price_cents));\n}\n\npub fn cart_total(cart: &Cart, discount_percent: i64) -> i64 {\n    let subtotal: i64 = cart.items.iter().map(|(_, price)| price).sum();\n    let discounted = apply_discount(subtotal, discount_percent);\n    discounted + tax_for(discounted, 8)\n}\n",
        ),
        (
            "src/notify.rs",
            "pub fn render_template(template: &str, total: &str) -> String {\n    template.replace(\"{total}\", total)\n}\n\npub fn send_receipt(email: &str, total: &str) -> String {\n    let body = render_template(\"Thanks for your order. Total: {total}\", total);\n    format!(\"receipt to {}: {}\", email, body)\n}\n",
        ),
        (
            "src/search.rs",
            "pub fn search_products<'a>(products: &[&'a str], query: &str) -> Vec<&'a str> {\n    let ranked = rank_results(products, query);\n    ranked\n}\n\npub fn rank_results<'a>(products: &[&'a str], query: &str) -> Vec<&'a str> {\n    let mut scored: Vec<(usize, &str)> = products\n        .iter()\n        .map(|p| (p.to_lowercase().matches(&query.to_lowercase()).count(), *p))\n        .filter(|(score, _)| *score > 0)\n        .collect();\n    scored.sort_by(|a, b| b.0.cmp(&a.0));\n    scored.into_iter().map(|(_, p)| p).collect()\n}\n",
        ),
        (
            "src/inventory.rs",
            "pub struct Stock {\n    pub available: i64,\n    pub reserved: i64,\n}\n\npub fn reserve_stock(stock: &mut Stock, quantity: i64) -> bool {\n    if quantity > stock.available {\n        return false;\n    }\n    stock.available -= quantity;\n    stock.reserved += quantity;\n    true\n}\n\npub fn release_stock(stock: &mut Stock, quantity: i64) {\n    stock.reserved -= quantity;\n    stock.available += quantity;\n}\n",
        ),
        (
            "tests/payments_tests.rs",
            "use store::payments::{charge_card, refund_payment};\n\n#[test]\nfn charge_then_refund() {\n    let mut entries = Vec::new();\n    assert!(charge_card(&mut entries, money(500)).is_ok());\n    assert!(refund_payment(&mut entries, money(200)).is_ok());\n}\n",
        ),
        (
            "tests/auth_tests.rs",
            "use store::auth::{login, verify_token};\n\n#[test]\nfn login_token_verifies() {\n    let session = login(\"ajay\", true, 100).unwrap();\n    assert!(verify_token(&session, &session.token.clone(), 200));\n}\n",
        ),
        (
            "tests/cart_tests.rs",
            "use store::cart::{add_item, cart_total, Cart};\nuse store::pricing::apply_discount;\n\n#[test]\nfn total_with_discount() {\n    let mut cart = Cart { items: Vec::new() };\n    add_item(&mut cart, \"book\", 1000);\n    assert_eq!(apply_discount(1000, 10), 900);\n    assert!(cart_total(&cart, 10) > 900);\n}\n",
        ),
        (
            "tests/search_tests.rs",
            "use store::search::search_products;\n\n#[test]\nfn search_finds_matches() {\n    let hits = search_products(&[\"red shoes\", \"blue hat\"], \"shoes\");\n    assert_eq!(hits.len(), 1);\n}\n",
        ),
        (
            "README.md",
            "# Store backend\n\nPayments, cart, search, inventory, and account sessions for a small store.\n",
        ),
        (
            "docs/guide.md",
            "# Guide\n\nCharge a card, refund a payment, manage the cart, and search products.\n",
        ),
    ]
}

pub fn sample_index() -> RepoIndex {
    index_virtual(&sample_files())
}

/// In memory file map matching the fixture, for gate demonstrations.
pub fn sample_file_map() -> BTreeMap<String, String> {
    sample_files()
        .into_iter()
        .map(|(path, content)| (path.to_string(), content.to_string()))
        .collect()
}
