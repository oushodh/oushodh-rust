use serde::{Deserialize, Serialize};

use super::Extra;

/// One page of a list.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Page<T> {
    /// The records on this page: cards, or whole records from a `_full` call.
    pub items: Vec<T>,
    /// Pass it back as `cursor` for the next page. `None` on the last page.
    pub next: Option<String>,
    /// How many records match, across all pages.
    pub total: u64,
    /// Fields this version does not know.
    #[serde(flatten)]
    pub extra: Extra,
}

/// The answer of a search: the best matches and the count of every match.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct SearchResult<T> {
    /// The best matches first, at most `limit`.
    pub items: Vec<T>,
    /// How many medicines match, including those past `limit`.
    pub total: u64,
    /// Fields this version does not know.
    #[serde(flatten)]
    pub extra: Extra,
}
