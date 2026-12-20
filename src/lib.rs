//! repopilot: a coding assistant for a sample repository.
//!
//! The pipeline indexes files, symbols, imports, and tests, ranks files
//! for an issue with evidence lines, maps the issue to a work plan,
//! formats a patch proposal with a diff preview, selects tests, and
//! holds every write behind a named approval gate. The hard invariant
//! is zero writes without approval, checked in evaluation and in
//! property style tests.

pub mod cli;
pub mod evaluate;
pub mod fixture;
pub mod gate;
pub mod index;
pub mod models;
pub mod patch;
pub mod plan;
pub mod rank;
pub mod review;
pub mod testsel;
pub mod text;
