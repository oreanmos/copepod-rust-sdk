//! Reads a list answer whichever way the server sends it.

use std::fmt;
use std::marker::PhantomData;

use serde::de::value::{MapAccessDeserializer, SeqAccessDeserializer};
use serde::de::{Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};

use crate::models::ListResult;

/// A list answer as a [`ListResult`]: `{items, page, ...}`, or a bare array,
/// which reads as one full page.
pub(crate) struct ListAnswer<T>(pub(crate) ListResult<T>);

impl<'de, T: Deserialize<'de>> Deserialize<'de> for ListAnswer<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        // Not `#[serde(untagged)]`: that would hide why an item does not decode.
        deserializer
            .deserialize_any(ListVisitor(PhantomData))
            .map(Self)
    }
}

struct ListVisitor<T>(PhantomData<T>);

impl<'de, T: Deserialize<'de>> Visitor<'de> for ListVisitor<T> {
    type Value = ListResult<T>;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a page object or an array")
    }

    fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<Self::Value, A::Error> {
        let items = Vec::<T>::deserialize(SeqAccessDeserializer::new(seq))?;
        Ok(ListResult {
            page: 1,
            per_page: items.len() as u32,
            total_items: items.len() as u64,
            total_pages: 1,
            items,
        })
    }

    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
        ListResult::deserialize(MapAccessDeserializer::new(map))
    }
}
