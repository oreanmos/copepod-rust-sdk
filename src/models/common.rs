use serde::{Deserialize, Serialize};

/// Paginated list response from the API.
///
/// Some routes answer with a bare array or without the page fields. Those lists
/// are complete, and read as one full page.
#[derive(Debug, Clone, Serialize)]
pub struct ListResult<T> {
    pub page: u32,
    pub per_page: u32,
    pub total_items: u64,
    pub total_pages: u32,
    pub items: Vec<T>,
}

/// Simple list response wrapping an items array (no pagination).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ItemsResponse<T> {
    pub items: Vec<T>,
}
