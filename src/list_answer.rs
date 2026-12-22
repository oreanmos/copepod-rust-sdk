//! Reads a [`ListResult`] whichever way the server sends the list.

use std::fmt;
use std::marker::PhantomData;

use serde::de::value::{MapAccessDeserializer, SeqAccessDeserializer};
use serde::de::{Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};

use crate::models::ListResult;

/// A page object, `{ "items": [...] }` alone, or a bare array. Page fields the
/// server leaves out describe one full page.
impl<'de, T: Deserialize<'de>> Deserialize<'de> for ListResult<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        // Not `#[serde(untagged)]`: that would hide why an item does not decode.
        deserializer.deserialize_any(ListVisitor(PhantomData))
    }
}

/// The page object, with every page field optional.
#[derive(serde::Deserialize)]
struct Page<T> {
    page: Option<u32>,
    per_page: Option<u32>,
    total_items: Option<u64>,
    total_pages: Option<u32>,
    items: Vec<T>,
}

impl<T> From<Page<T>> for ListResult<T> {
    fn from(page: Page<T>) -> Self {
        Self {
            page: page.page.unwrap_or(1),
            per_page: page.per_page.unwrap_or(page.items.len() as u32),
            total_items: page.total_items.unwrap_or(page.items.len() as u64),
            total_pages: page.total_pages.unwrap_or(1),
            items: page.items,
        }
    }
}

struct ListVisitor<T>(PhantomData<T>);

impl<'de, T: Deserialize<'de>> Visitor<'de> for ListVisitor<T> {
    type Value = ListResult<T>;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a page object or an array")
    }

    fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<Self::Value, A::Error> {
        let items = Vec::deserialize(SeqAccessDeserializer::new(seq))?;
        Ok(Page {
            page: None,
            per_page: None,
            total_items: None,
            total_pages: None,
            items,
        }
        .into())
    }

    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
        Page::deserialize(MapAccessDeserializer::new(map)).map(Into::into)
    }
}
