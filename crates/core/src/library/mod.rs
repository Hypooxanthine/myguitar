//! The library: the scores myguitar owns, as PDFs, with their tags.
//!
//! Scores enter it by import (a copy; the original is never touched). A
//! [`Filter`] picks the scores shown and an [`Order`] sorts them; an import
//! [`Plan`] shows what an import will do before it happens. A [`Selection`]
//! picks shown scores to act on together.

mod files;
mod filter;
mod import;
mod name;
mod order;
mod score;
mod selection;
mod suggestion;
mod tool;

#[cfg(any(test, feature = "test-support"))]
pub mod testing;

pub use files::{Files, Walk};
pub use filter::{Filter, TagCount};
pub use import::{
    Candidate, Item, Plan, Problem, Progress, Proposal, Relevance, Status, SuggestedTag,
};
pub use myguitar_score_header::Category;
pub use name::{InvalidName, TagName, Title, fold};
pub use order::{Order, TagOrder};
pub use score::{Fingerprint, Score, ScoreId, is_pdf};
pub use selection::{SelectMode, Selection};
pub use suggestion::Suggestion;
pub use tool::{Library, LibraryError, Merge};
