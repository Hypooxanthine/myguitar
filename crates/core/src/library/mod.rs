//! The library: the scores myguitar owns, as PDFs, with their tags.
//!
//! Scores enter it by import (a copy; the original is never touched). A
//! [`Filter`] picks the scores shown; an import [`Plan`] shows what an
//! import will do before it happens.

mod files;
mod filter;
mod import;
mod name;
mod score;
mod tool;

#[cfg(any(test, feature = "test-support"))]
pub mod testing;

pub use files::{Files, Walk};
pub use filter::{Filter, Match, TagCount};
pub use import::{Candidate, Item, Plan, Problem, Progress, Proposal, Status};
pub use name::{InvalidName, TagName, Title, fold};
pub use score::{Fingerprint, Score, ScoreId, is_pdf};
pub use tool::{Library, LibraryError, Merge};
